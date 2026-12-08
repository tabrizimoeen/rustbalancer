# ADR 0009: bounded HTTP transfer observability

Status: accepted, 2026-12-08. Issue 2.

## Context

Response status and awaiting-header counters cannot identify incomplete bodies
or upgraded tunnel resource lifetimes. We need fixed-cost observations without
arbitrary labels or a registry retaining every backend ever configured.

## Decision

Metrics owns fixed atomic histograms and shared RAII transfer ownership. Proxy
creates one transfer after admission, with parts for the upstream-header future,
upload, download and any tunnel. The final owner releases one active request and
records one outcome/duration. Dropped unfinished parts are cancellations; errors
and deadlines take precedence. Existing streaming, permit ownership, deadlines
and request replay policy are preserved.

An observed Hyper connector records future duration and errors/cancellation.
This measures connector work rather than pure TCP latency; pool reuse creates
no observation. Exact scopes are in the [metrics reference](../../crates/lb-metrics/README.md).

Admin builds backend metrics in fully validated routing snapshots, deduplicated
by protocol and authority. Proxy selects against that same snapshot. Labels use
bounded slots and protocol; only current slots are scraped and counters reset
on reload. Retired state survives solely for in-flight requests. Global counters
continue across reloads. Authenticated status provides slot-to-upstream mapping
and generation. No generation/address/user data is added to metric labels.

Dependencies remain acyclic: proxy -> admin/metrics, admin -> config/metrics,
config -> routing; metrics uses standard types and serde. Proxy reuses workspace
tower for the connector Service. No synchronous locks span awaits, no unbounded
samples are stored, and first-party code remains free of unsafe.

## Consequences

There is a shared transfer allocation per admitted request and a boxed future
per connector call. Histograms/backend state have fixed bounds. Slots are reused
on reload rather than representing permanent backend identities. Local completion
does not prove client application receipt; cancellation does not identify a peer.
The dashboard distinguishes 5xx responses from transfer errors. Measure overhead
against the previous binary under equivalent workloads before drawing conclusions.
