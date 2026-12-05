# RustBalancer project status

## Completed

- Phase 1 · Inspected and installed the current stable Rust toolchain in the build environment. Created the Edition 2024 Cargo workspace, engineering instructions, architecture documentation, typed domain and validated TOML, backend registry and per-backend accounting, Clap CLI, and JSON tracing.
- Phase 2 · Implemented one Tokio TCP listener, ordered concurrent Round Robin, bounded admission, streaming TCP forwarding with half-close preservation, upstream dial failover, per-attempt dial and whole-session deadlines, listener and backend accounting, and bounded graceful draining. Added six loopback integration tests.

- Phase 3 · Added five balancing strategies alongside Round Robin, validated per-backend weights, optional active TCP probes and passive dial checks, and per-backend circuit breakers with a single recovery trial.

## Architecture decisions

- The first backend slot is assigned in accept order. Failover tries each remaining backend at most once, before forwarding traffic.
- The connection cap bounds in-process session tasks. Additional TCP handshakes can queue in the OS backlog until admission becomes available.
- The lifetime deadline is measured from accept, including time spent dialing. The shutdown deadline runs independently after closing the listener.
- Configuration uses numeric endpoints and is fully parsed and validated at startup. Future-phase directories enter the Cargo workspace when their implementations land.

## Verification

Linux x86_64, Rust and Cargo 1.100.1.

| Quality gate | Phase 1 | Phase 2 | Phase 3 |
| --- | --- | --- | --- |
| `cargo fmt --all` | Passed | Passed | Passed |
| `cargo fmt --all -- --check` | Passed | Passed | Passed |
| `cargo check --workspace --all-targets` | Passed | Passed | Passed |
| `cargo clippy --workspace --all-targets --all-features -- -D warnings` | Passed | Passed | Passed |
| `cargo test --workspace --all-features` | 7 passed | 13 passed, including 6 TCP integration tests | 22 passed, including 8 TCP integration tests |
| `cargo build --workspace --release` | Passed | Passed | Passed |

The TCP integration suite verifies three-backend rotation and 128 KiB transfers, both directions of half-close, dial failover, admission backpressure, the session deadline, successful drain, forced cancellation, and counter release.

A Linux smoke test launched the release binary with the shipped configuration on port 8080. Four connections reached backends on ports 8081, 8082, 8083, then 8082 after taking port 8081 offline. Final counters showed four accepted sessions and one failed dial. SIGTERM exited with code 0.

`cargo check --locked --workspace --all-targets --target x86_64-pc-windows-msvc` passed from Linux. Native Windows execution remains unverified.

Phase 3 passed all six workspace gates and the Windows MSVC cross-check. The eight TCP integration tests passed five additional consecutive runs. The new tests cover backend ejection after dial failures, active recovery, and single-trial admission. A release smoke test sent 80 TCP connections through smooth weighted Round Robin and observed 50, 20, and 10 connections for configured weights 5, 2, and 1.

## Known limitations

- One Layer 4 listener and one backend pool. Each upstream requires a numeric IP address and new TCP connection.
- A backend that fails after connect closes the session. Health checks are opt-in and measure TCP connection success. They do not measure application-level readiness.
- The timeout is a maximum session lifetime. Idle timeouts and per-backend connection caps are outside the current configuration.
- Configuration rejects direct self-references and wildcard loopback references. Network aliases, local interface addresses reached through a wildcard bind, and NAT require separate deployment validation.
- Throughput, latency, and relative performance remain unmeasured.

## Pending phases

| Phase | Scope |
| --- | --- |
| 4 · HTTP engine | Hyper HTTP/1.1 and HTTP/2 proxy, upstream pooling, streaming, routing and header policy, WebSocket and gRPC |
| 5 · Security | Rustls termination, rate limiting, resource safeguards, secure configuration, and admin authentication |
| 6 · Management | Axum REST API, ArcSwap reload, Prometheus metrics, and web dashboard |
| 7 · Production readiness | Docker and Compose, stress tests, Criterion benchmarks, reproducible HAProxy and NGINX comparisons, deployment guide |
