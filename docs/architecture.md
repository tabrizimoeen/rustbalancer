# RustBalancer architecture

The application owns process startup, logging, and signals. Configuration parses and validates TOML. Core owns backend identities, addresses, and connection counts. Balancing orders candidates over a validated backend registry. Transport owns listeners, admission, upstream dialing, and bidirectional streaming. Health owns per-backend circuit state and TCP probe timing. Routing validates and selects HTTP routes. Proxy owns the Hyper listener, upstream connection pools, streaming, and upgraded sockets. Security owns TLS configuration, request admission by rate, and management authentication.

The application depends on config, TCP transport, and HTTP proxy. TCP transport uses config, balancing, and health. HTTP proxy uses config, routing, and security. Config depends on core and routing. Balancing depends on core. Core depends only on standard types and typed errors.

Future crates are reserved for metrics and administration. Their directories enter the Cargo workspace when those phases implement them.
