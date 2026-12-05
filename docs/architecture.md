# RustBalancer architecture

The application owns process startup, logging, and signals. Configuration parses and validates TOML. Core owns backend identities, addresses, and connection counts. Balancing orders candidates over a validated backend registry. Transport owns listeners, admission, upstream dialing, and bidirectional streaming. Health owns per-backend circuit state and TCP probe timing.

Dependency direction is application → config and transport, transport → config, balancing, and health, and config and balancing → core. Core depends only on standard types and typed errors.

Future crates are reserved for HTTP proxying, routing, security, metrics, and administration. Their directories enter the Cargo workspace when those phases implement them.
