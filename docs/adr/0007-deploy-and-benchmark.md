# ADR 0007 · Container deployment and HTTP benchmarks

The container build produces a locked Release executable in a Rust builder, then copies it into a matching-family Debian runtime. The runtime uses an unprivileged UID. The Compose test deployment shares a network namespace with its loopback fixtures to retain deterministic numeric upstream addresses without fixed Docker subnets. It publishes only the local data listener.

The end-to-end comparison launches sequential native proxies on the same address with the same fixtures and workload. The test validates response status, bytes, and backend coverage before reporting throughput and latency. The direct baseline helps identify the limits of the load generator and fixture. Criterion separately measures routing and upstream selection in-process so network effects do not mask changes in route lookup.
