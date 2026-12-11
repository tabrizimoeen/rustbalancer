# ADR 0010: distinguish workload success from benchmark quality

Status: accepted, 2026-12-11. Issue 1.

## Context

Two local protocol suites completed all requests considered successful by the
client while the host entered sleep/Modern Standby. A temporary wake request
also did not by itself prove an uninterrupted run. Such PASS flags cannot
establish repeatable timing or comparative performance.

## Decision

Keep workload checks separate from environmental qualification. The Windows
protocol wrapper records `workload_passed` and a Kernel-Power `quality_audit`;
overall `passed` requires both. An unreadable audit is a failure, not evidence
that no suspend occurred. Old interrupted reports preserve their workload
counts and are explicitly marked ineligible for performance comparisons.

Non-smoke wrapper runs require observed AC power, acquire a temporary
system/display wake request, and restore prior thread state in finally.
Persistent power settings are unchanged; explicit user sleep is not overridden.
The Linux runner records wall/monotonic clock differences and rejects gaps over
one second, but that check alone cannot detect every host/VM pause. Direct
Linux invocation requires its own host sleep control/audit.

Run native timing separately from Valgrind instruction/allocation profiling.
Callgrind instruction counts are not CPU cycles or native throughput. DHAT
workload deltas include startup, readiness and teardown effects; source
attribution can omit inlined work. Interpret these as workload observations,
not universal per-request contracts or algorithm rankings.

Protocol preflight verifies negotiation, TLS identity and expected payload.
Bulk h2load measures successful HTTP status/completion, with that payload-check
limitation stated explicitly. Warmup uses a separate client invocation and
primes the persistent proxy/backend; it does not preserve downstream client
connections for the measured invocation. Keep raw output, command metadata,
histogram summaries, bounded resource samples and source snapshots outside Git
under the user's report-retention policy. Ephemeral TLS keys are not retained.

## Consequences

An engine PASS can still fail the quality gate and require a clean rerun.
Auditing is conservative; it does not isolate the proxy from every competing
host workload or establish statistical significance. Fixed-duration/repetition
and file/sample bounds prevent unbounded report growth. Timeout/SIGTERM paths
must save failed reports and release child processes and wake ownership.
