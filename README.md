# RustBalancer

RustBalancer is a Rust Edition 2024 TCP load balancer. The current implementation forwards byte streams through one listener to an ordered backend pool. See [project status](PROJECT_STATUS.md) for the development roadmap and verification results.

## Run the example

From the project root, start an upstream in each of three terminals. These are Python HTTP servers for the demo. RustBalancer forwards their TCP streams.

```sh
python -m http.server 8081 --bind 127.0.0.1
python -m http.server 8082 --bind 127.0.0.1
python -m http.server 8083 --bind 127.0.0.1
```

In a fourth terminal, validate and run RustBalancer with the checked-in dependency lockfile.

```sh
cargo run --locked -- --config config/example.toml check
cargo run --locked --release -- --config config/example.toml run
```

Open http://127.0.0.1:8080 or run `curl http://127.0.0.1:8080/`. Each new TCP connection advances the round-robin cursor. Stop one backend to observe dial failover. Set `RUST_LOG=lb_transport=debug,info` in your shell to see individual failed dials. Press Ctrl+C to stop accepting and drain existing sessions. On Linux, SIGTERM also drains.

## TCP configuration

| Key | Example | Meaning |
| --- | --- | --- |
| `tcp.listen` | `127.0.0.1:8080` | Listener socket address. Port 0 requests a port from the OS. |
| `tcp.algorithm` | `round_robin` | Algorithm available in this phase. |
| `tcp.max_connections` | `1024` | Maximum tracked session tasks, including upstream dialing. |
| `tcp.connect_timeout_ms` | `1000` | Deadline for each individual upstream dial. |
| `tcp.session_timeout_ms` | `300000` | Maximum wall-clock lifetime from accept, including dialing and forwarding. |
| `tcp.drain_timeout_ms` | `10000` | Time allowed for outstanding sessions to drain after the listener closes. |
| `backends` | `backend-1` at `127.0.0.1:8081` | One to 256 uniquely named upstream socket addresses, in selection order. |

Provision OS file descriptors for the configured cap. Each active forwarding session uses two sockets. Leave room for listeners and runtime overhead. Keep backend addresses separate from every interface that can reach the listener, especially when using a wildcard bind or NAT.

## Verify

```sh
cargo fmt --all -- --check
cargo check --workspace --all-targets
cargo clippy --workspace --all-targets --all-features -- -D warnings
cargo test --workspace --all-features
cargo build --workspace --release
```

See the [architecture](docs/architecture.md), [workspace ADR](docs/adr/0001-workspace-boundaries.md), and [TCP ADR](docs/adr/0002-tcp-admission-and-drain.md).

## Explore the code with Graphify

Download [the interactive graph](graphify-out/graph.html) and open it in a browser, or read [the graph report](graphify-out/GRAPH_REPORT.md). The graph indexes Rust symbols, relationships, and Cargo workspace dependencies. Generation runs locally without an API key and does not index Markdown or TOML configuration contents.

From the repository root, install the pinned Graphify CLI and regenerate the graph:

```sh
uv tool install graphifyy==0.9.127
graphify extract . --code-only --cargo --force
graphify cluster-only . --no-label
graphify explain TcpServer
```

For the optional Codex skill, run `graphify install --project --platform codex` in your clone. The upstream installer writes project-level assistant instructions and a Codex hook.
