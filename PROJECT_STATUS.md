# RustBalancer project status

## Completed

- Phase 1 · Inspected and installed the current stable Rust toolchain in the build environment. Created the Edition 2024 Cargo workspace, engineering instructions, architecture documentation, typed domain and validated TOML, backend registry and per-backend accounting, Clap CLI, and JSON tracing.
- Phase 2 · Implemented one Tokio TCP listener, ordered concurrent Round Robin, bounded admission, streaming TCP forwarding with half-close preservation, upstream dial failover, per-attempt dial and whole-session deadlines, listener and backend accounting, and bounded graceful draining. Added six loopback integration tests.

- Phase 3 · Added five balancing strategies alongside Round Robin, validated per-backend weights, optional active TCP probes and passive dial checks, and per-backend circuit breakers with a single recovery trial.

- Phase 4 · Added a Hyper reverse proxy with HTTP/1.1 and HTTP/2 prior knowledge, host and path routing, upstream connection pooling, streaming uploads and downloads, HTTP/1.1 WebSocket tunnels, and HTTP/2 gRPC frame and trailer forwarding.

- Phase 5 · Added Rustls HTTPS termination with ALPN, handshake admission and timeout, a global HTTP token bucket, and an opt-in bearer-protected administration health endpoint.

- Phase 6 · Added an isolated local Axum management listener, authenticated Persian dashboard and management API, Prometheus-format HTTP metrics, and atomic HTTP route reload with ArcSwap.

## Architecture decisions

- The first backend slot is assigned in accept order. Failover tries each remaining backend at most once, before forwarding traffic.
- The connection cap bounds in-process session tasks. Additional TCP handshakes can queue in the OS backlog until admission becomes available.
- The lifetime deadline is measured from accept, including time spent dialing. The shutdown deadline runs independently after closing the listener.
- Configuration uses numeric endpoints and is fully parsed and validated at startup. Future-phase directories enter the Cargo workspace when their implementations land.

## Verification

Linux x86_64, Rust and Cargo 1.100.1.

| Quality gate | Phase 1 | Phase 2 | Phase 3 | Phase 4 | Phase 5 | Phase 6 |
| --- | --- | --- | --- | --- | --- | --- |
| `cargo fmt --all` | Passed | Passed | Passed | Passed | Passed | Passed |
| `cargo fmt --all -- --check` | Passed | Passed | Passed | Passed | Passed | Passed |
| `cargo check --workspace --all-targets` | Passed | Passed | Passed | Passed | Passed | Passed |
| `cargo clippy --workspace --all-targets --all-features -- -D warnings` | Passed | Passed | Passed | Passed | Passed | Passed |
| `cargo test --workspace --all-features` | 7 passed | 13 passed, including 6 TCP integration tests | 22 passed, including 8 TCP integration tests | 32 passed, including 8 TCP and 8 HTTP integration tests | 39 passed, including 8 TCP, 11 HTTP and 1 management integration test | 44 passed, including 8 TCP, 12 HTTP and 2 management integration tests |
| `cargo build --workspace --release` | Passed | Passed | Passed | Passed | Passed | Passed |

The TCP integration suite verifies three-backend rotation and 128 KiB transfers, both directions of half-close, dial failover, admission backpressure, the session deadline, successful drain, forced cancellation, and counter release.

A Linux smoke test launched the release binary with the shipped configuration on port 8080. Four connections reached backends on ports 8081, 8082, 8083, then 8082 after taking port 8081 offline. Final counters showed four accepted sessions and one failed dial. SIGTERM exited with code 0.

`cargo check --locked --workspace --all-targets --target x86_64-pc-windows-msvc` passed from Linux. Native Windows execution remains unverified.

Phase 3 passed all six workspace gates and the Windows MSVC cross-check. The eight TCP integration tests passed five additional consecutive runs. The new tests cover backend ejection after dial failures, active recovery, and single-trial admission. A release smoke test sent 80 TCP connections through smooth weighted Round Robin and observed 50, 20, and 10 connections for configured weights 5, 2, and 1.

Phase 4 passed all six workspace gates and the Windows MSVC cross-check. The HTTP integration tests cover routing precedence, repeat-header filtering, upstream connection reuse, gRPC status trailers, both directions of a WebSocket tunnel, streaming uploads and downloads, overload, stream deadlines, first-request deadlines, and POST failure without retry. A release smoke test ran the sample configuration with two real loopback HTTP backends. Both routes returned the expected backend, including query preservation and the segment boundary case.

Phase 5 passed all six Linux workspace gates. The TLS integration client verified the test certificate and negotiated HTTP/1.1 and HTTP/2 over TLS. The release smoke test forwarded a request over trusted HTTPS and verified management responses of 401 without credentials and 200 with the configured token. The Windows MSVC cross-check was attempted and stopped while building ring because the Linux runner lacks the MSVC librarian `lib.exe`. Native Windows remains unverified for this phase.

Phase 6 passed all six Linux workspace gates and `node --check dashboard/dashboard.js`. A release smoke test verified the dashboard's authentication challenge and asset delivery on the local management listener, HTTP forwarding on the data listener, Prometheus exposition, switching to a second live backend through reload, and preservation of the first backend after an invalid configuration. The Windows MSVC check remains blocked in the Linux runner by the missing MSVC librarian `lib.exe`.

Phase 6 HTTP pool follow-up passed all six Linux gates. A keep-alive integration test and a release smoke test each verified HTTP Round Robin across three real backends. The release management API listed all three sample endpoints, and the reload integration test verified that additional upstreams become visible after a route reload.

## Known limitations

- The HTTP listener accepts HTTP/1.1 and HTTP/2 over optional downstream TLS. Upstreams still use cleartext HTTP/1.1 or h2c. WebSocket upgrades use HTTP/1.1. gRPC is passed through over HTTP/2, with direct HTTP errors on proxy failures. HTTP/2 extended CONNECT remains future work.
- Rate limiting is global per HTTP proxy process. The local dashboard and Prometheus metrics describe the HTTP listener. Atomic reload applies to HTTP routes. Listener configuration, credentials and TLS material require a restart.
- HTTP routes rotate per request across configured upstreams. Active health tracking and HTTP request retries remain outside the HTTP pool implementation. TCP mode provides separate balancing and checks.

- One Layer 4 listener and one backend pool. Each upstream requires a numeric IP address and new TCP connection.
- A backend that fails after connect closes the session. Health checks are opt-in and measure TCP connection success. They do not measure application-level readiness.
- The timeout is a maximum session lifetime. Idle timeouts and per-backend connection caps are outside the current configuration.
- Configuration rejects direct self-references and wildcard loopback references. Network aliases, local interface addresses reached through a wildcard bind, and NAT require separate deployment validation.
- Throughput, latency, and relative performance remain unmeasured.

## Pending phases

| Phase | Scope |
| --- | --- |
| 7 · Production readiness | Docker and Compose, stress tests, Criterion benchmarks, reproducible HAProxy and NGINX comparisons, deployment guide |
