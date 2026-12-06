# ADR 0008 · Duration-based endurance and TCP algorithm benchmarks

The existing fixed-request HTTP comparison remains useful for comparing proxy
implementations. A separate duration-based harness adds constant-concurrency
load, stepped stress, recovery and soak workloads. One proxy process survives
all HTTP phases so restarting cannot hide state accumulation. Admission limits
stay fixed during stress; expected overload responses are counted, while normal
load and recovery require zero errors by default. Response corruption always
fails validation. Per-window checks prevent a long aggregate hiding a bad interval.

Successful latency uses a bounded 0.1ms histogram instead of retaining every
request. End-of-phase unfinished requests are reported as censored, separately
from timeouts completed before the deadline. The harness writes periodic JSONL
samples and records Linux RSS/file-descriptor counts. Resource trends are evidence
for review, not an automatic memory-leak verdict.

All six configurable algorithms operate in TCP mode. Their benchmark therefore
creates a fresh TCP connection for every validated fixture response and measures
connect plus response latency. HTTP keep-alive would mostly measure forwarding
after a single selection and would not exercise per-connection balancing. Multiple
loopback source IPs exercise hash affinity; equal weights are the default and
unequal weights are an explicit separate workload. Each algorithm gets a fresh
process, warmup and repeated measurements with rotated ordering.

A standard-library Python runner builds release, optionally verifies Rust quality
gates, runs workloads sequentially, and saves dated logs and readable summaries.
A PowerShell wrapper uses WSL for the current Windows development environment.
No benchmark number is presented as production capacity: the client, fixture and
proxy share a host, and TCP session churn differs from long-lived production flows.

On WSL hosts with Docker/Kubernetes network rules, short TCP flows can exhaust
the shared conntrack table and cause readiness probes to time out. The Windows
wrapper offers an explicit `-IsolatedNetwork` mode: create a temporary Linux
network namespace, enable its loopback, then drop to the normal WSL user before
running tools. This avoids changing global conntrack limits or flushing another
application's connections. The namespace has no external network; build/download
dependencies first and reuse the release binary. Reports record namespace and
conntrack diagnostics, and TCP child logs survive failed runs. Compare results
only across equivalent network environments.
