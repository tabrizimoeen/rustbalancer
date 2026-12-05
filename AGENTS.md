# RustBalancer engineering instructions

- Use stable Rust, Edition 2024, and the Cargo workspace. Forbid unsafe code in first-party crates.
- Use Tokio and Hyper for the core engine. Keep dependency directions documented and acyclic.
- Keep request paths free of panics and synchronous locks across await points. Use bounded resources, streaming I/O, cancellation-safe ownership, and atomic accounting where appropriate.
- Preserve TCP half-closes. Never automatically replay potentially transmitted non-idempotent HTTP requests.
- Validate all configuration before activation. Require authentication for administrative endpoints by default.
- Maintain Windows development and Linux deployment support. Document major decisions in ADRs.
- Run formatting, workspace checks, strict Clippy, tests, and release builds at each phase. Record actual results in PROJECT_STATUS.md. Measure before making performance claims.

## Graphify

Use the committed `graphify-out/graph.json` to orient yourself in the Rust code and Cargo dependency graph. Confirm important details against the source. When changing Rust code or Cargo manifests, regenerate the graph using the commands in the README.
