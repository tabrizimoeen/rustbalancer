# ADR 0002 · TCP admission, failover, and drain

The listener stops calling accept when its bounded task set reaches the configured connection cap. The operating system provides the pending TCP backlog. Each accepted socket receives one round-robin starting slot. On a dial error or dial deadline, the same session walks the remaining configured addresses once. The first connected socket owns the session for its lifetime.

Tokio copies both directions with bounded buffers and propagates each EOF independently using write shutdown. Per-backend and listener-wide counters use RAII, so normal close, timeout, and cancellation release their counts. A wall-clock deadline starts on accept and bounds both dialing and transfer. Each dial also has its own deadline.

A shutdown signal closes the listener before draining existing sessions. The drain timer bounds the wait, after which the server cancels and joins outstanding tasks. SIGINT and SIGTERM initiate shutdown on Unix. Ctrl+C initiates shutdown on Windows.
