# lb-metrics

Atomic HTTP proxy counters, fixed histograms and cancellation-safe transfer
accounting. See [ADR 0009](../../docs/adr/0009-http-observability.md).

The authenticated management endpoint exports `rustbalancer_http_*`. Management
requests are excluded from data request/response and header metrics. The status
API exposes global fields as JSON and current slot mappings in `backend_slots`.
Existing connection counters measure accepted sockets on the data listener:
the dedicated admin listener is excluded, but legacy health requests sharing
the data listener necessarily share its socket accounting.

| Metric suffix | Meaning |
| --- | --- |
| `requests_awaiting_headers` | Handler futures awaiting a response, ending when headers are ready; includes validation/local errors. |
| `header_seconds` | Global: handler entry until response headers. Backend: upstream-client request until upstream headers or terminal error/deadline; includes pool acquisition, possible dial and upload overlap. Canceled header futures have no observation. |
| `transfers_active` | Admitted logical requests with a live upload, download, header future or tunnel. One request counts once, including overlapping streams. |
| `transfers_completed_total` | All tracked parts ended normally. Local stream completion cannot prove client application receipt. An HTTP 5xx body can complete normally. |
| `transfers_canceled_total` | A tracked part dropped before end-of-stream; includes cancellation/shutdown without inferring which peer caused it. |
| `transfers_failed_total` | Upstream client, stream or tunnel error; includes truncated upstream responses and dial failures. |
| `transfers_timed_out_total` | Proxy request/body or tunnel deadline elapsed. Connector errors, including connect timeout, count as dial/transfer failures instead. |
| `transfer_seconds` | Admission until the final tracked part releases, for all terminal outcomes, including the full tunnel lifetime. |
| `capacity_rejected_total` | Local 503 from full admission semaphore or tunnel handoff channel. Upstream 503 does not increment it. |
| `dial_seconds` | Global only: connector future from call to return/drop, including resolution/connection; excludes pool reuse and readiness waits. Not a pure TCP syscall timer. |
| `dial_errors_total`, `dial_canceled_total` | Global only: connector error, or connector future dropped before returning. |

Histograms export cumulative `_bucket`, `_sum` (seconds) and `_count` series.
Finite bounds are .001, .005, .01, .025, .05, .1, .25, .5, 1, 5, 30 and 120
seconds, then +Inf. Internally each observation updates one bin and a microsecond
sum. Scrapes use independent atomic loads; fields are not a transactional
snapshot and can temporarily differ under concurrent updates.

Terminal outcomes are mutually exclusive: timeout takes precedence over error,
then cancellation, then normal completion. Upload/download errors do not double
count a request. Active accounting ends when the final shared owner drops;
existing capacity permits keep their cancellation-safe lifetime.

Backend series add only `backend_slot` and `protocol` (`http1`/`h2c`). Slots sort
by protocol then authority; duplicate destinations share state within a routing
snapshot. At most 256 unique addresses and two protocols give at most 512 current
entries. No address, URL or client data becomes a metric label. Slot mapping can
change and counters reset on every successful reload; correlate with the status
API generation/mapping. Retired snapshots are not scraped. In-flight requests
may retain their routing snapshot while awaiting headers; streaming bodies retain
their selected backend's metrics. These lifetimes are bounded by active work;
no historical registry grows with reloads. Global metrics include transfers from
retired snapshots.

Select `{backend_slot=""}` for global series and `{backend_slot=~".+"}` for
backend series; summing both double-counts work. Connector metrics are global
only. Rejections before backend selection are also global (the corresponding
backend capacity counters remain zero).
