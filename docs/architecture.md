# RustBalancer architecture

The application owns process startup, logging, and signals. Configuration parses and validates TOML. Core owns backend identities, addresses, and connection counts. Balancing orders candidates over a validated backend registry. Transport owns listeners, admission, upstream dialing, and bidirectional streaming. Health owns per-backend circuit state and TCP probe timing. Routing validates and selects HTTP routes. Proxy owns the Hyper listener, upstream connection pools, streaming, and upgraded sockets. Security owns TLS configuration, request admission by rate, and management authentication. Admin owns the Axum API, dashboard assets and atomic route snapshots. Metrics owns bounded HTTP counters and Prometheus formatting.

The application depends on config, TCP transport, and HTTP proxy. TCP transport uses config, balancing, and health. HTTP proxy uses config, routing, security, admin, and metrics. Admin uses config, routing, security, and metrics. Config depends on core and routing. Balancing depends on core. Core depends only on standard types and typed errors.

The management listener is local and uses a dedicated port, separate from proxied upstream content.

HTTP observability uses fixed atomic histograms and shared transfer ownership in
metrics. Proxy tracks header futures, upload/download bodies and upgraded tunnels
without extending permit lifetimes beyond those resources. Admin owns bounded
backend metric slots inside each atomic routing snapshot, so reload does not
retain historical backend series. See [ADR 0009](adr/0009-http-observability.md)
and the [metric definitions](../crates/lb-metrics/README.md).
