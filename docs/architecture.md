# RustBalancer architecture

The application owns process startup, logging, and signals. Configuration parses and validates TOML. Core owns backend identities, addresses, and connection counts. Balancing orders candidates over a validated backend registry. Transport owns listeners, admission, upstream dialing, and bidirectional streaming.

Dependency direction is application → config and transport, transport → config and balancing, and config and balancing → core. Core depends only on standard types and typed errors.

Future crates are reserved for HTTP proxying, routing, health, security, metrics, and administration. Their directories enter the Cargo workspace when those phases implement them.
