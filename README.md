# RustBalancer

RustBalancer is a Rust Edition 2024 TCP load balancer and HTTP reverse proxy. TCP mode forwards byte streams to an ordered pool. HTTP mode selects an upstream by host and path and streams requests and responses. See [project status](PROJECT_STATUS.md) for the development roadmap and verification results.

Source: [GitHub](https://github.com/tabrizimoeen/rustbalancer) ·
[GitLab](https://gitlab.com/tabrizimoeen/rustbalancer).

The [latest completed local test summary](benches/results/20261207-061855-750961Z/SUMMARY.txt)
includes HTTP stress/recovery, a thirty-minute Soak and all six TCP algorithms.
The [earlier interactive report](benches/results/20261206-183519-883781Z/REPORT.html)
covers the separate 2026-12-06 run with a three-minute Soak; download its HTML
and open it in a browser to use its charts.

## Benchmark results

Local run on **2026-12-07** (`20261207-061855-750961Z`): Linux on WSL 2, one Tokio worker, logging off,
three loopback backends and 1 KiB response bodies. The load generator, backends
and proxy share one machine; networking uses an isolated Linux namespace.

### HTTP load, recovery and thirty-minute Soak

HTTP/1.1 uses persistent connections with 16 clients in the stages below.

| Stage | Duration | Successful responses | Errors | Successful requests/s | p95 ms | p99 ms |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| Load | 60 s | 1,893,944 | 0 | 31,563.7 | 0.9 | 2.1 |
| Recovery after stress | 60.1 s | 895,770 | 0 | 14,915.4 | 2.9 | 6.0 |
| Soak | 1,800 s | 56,397,429 | 0 | 31,331.8 | 0.9 | 1.8 |

Stress steps use 16, 32, 64, 128 and 256 clients with a fixed **32-request
in-flight limit**. Overload errors appear at 64 clients and above; recovery
returns to zero errors. Stress PASS means the proxy survived overload and
recovered, not that every overloaded request succeeded. First/last Soak RSS
was 17,460/17,460 KiB and file descriptor counts were 44/43. The saved samples
track resources at approximately 30-second intervals. Sixteen requests still
in flight at the Soak deadline are counted separately from completed errors.
This establishes the observed thirty-minute behavior for this workload only.

### TCP balancing algorithms

32 clients across 32 loopback source IPs, equal backend weights, three
20-second measurements per algorithm after 3-second warmups. Every request
opens a new TCP connection; latency includes connection establishment and the
complete response. Values below are medians of the three per-run statistics.

| Algorithm | Successful connections/s | p95 ms | p99 ms |
| --- | ---: | ---: | ---: |
| Round Robin | 5,205.1 | 8.2 | 14.1 |
| Smooth Weighted Round Robin | 4,992.4 | 8.6 | 15.5 |
| Least Connections | 5,325.7 | 6.8 | 11.4 |
| Weighted Least Connections | 5,111.5 | 7.9 | 14.3 |
| IP Hash | 5,147.2 | 7.6 | 12.3 |
| Consistent Hash | 5,253.8 | 7.2 | 11.6 |

All 18 TCP measurements passed with 1,881,369 successful responses and zero
completed errors. Latency percentiles
include successful responses only; unfinished requests at measurement deadlines
are reported separately.
These are **shared-host loopback measurements, not production capacity or a
general algorithm ranking**. HTTP and TCP use different connection workloads.

[HTTP raw data](benches/results/20261207-061855-750961Z/endurance.json) ·
[TCP raw data](benches/results/20261207-061855-750961Z/algorithms.json) ·
[Quality gates](benches/results/20261207-061855-750961Z/summary.json) ·
[Reproduce the tests](docs/performance-testing.md)

## Run the Docker Compose demo

```sh
docker compose up --build --wait
curl -fsS http://127.0.0.1:9080/
```

The demo starts the proxy and three labeled HTTP backends. See [deployment](docs/deployment.md) for configuration and shutdown, and [benchmarks](benches/README.md) for Criterion and the comparative HTTP load tool.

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
| `tcp.algorithm` | `round_robin` | Strategy for selecting a backend for each new TCP connection. |
| `tcp.max_connections` | `1024` | Maximum tracked session tasks, including upstream dialing. |
| `tcp.connect_timeout_ms` | `1000` | Deadline for each individual upstream dial. |
| `tcp.session_timeout_ms` | `300000` | Maximum wall-clock lifetime from accept, including dialing and forwarding. |
| `tcp.drain_timeout_ms` | `10000` | Time allowed for outstanding sessions to drain after the listener closes. |
| `backends` | `backend-1` at `127.0.0.1:8081` | One to 256 uniquely named upstream socket addresses, in selection order. |

### Balancing and health

| Algorithm | Selection |
| --- | --- |
| `round_robin` | Rotate through the pool once per accepted connection. |
| `smooth_weighted_round_robin` | Interleave primary choices according to backend `weight`. |
| `least_connections` | Prefer the fewest active or dialing sessions. |
| `weighted_least_connections` | Prefer the lowest projected load, calculated as (active and dialing sessions + 1) / weight. |
| `ip_hash` | Choose a starting slot from the client IP address. |
| `consistent_hash` | Rank backend identities using rendezvous hashing and the client IP address. Adding a backend changes only the keys it wins. |

Set `weight` on each `[[backends]]` entry for the weighted algorithms. Weights default to 1 and accept integers from 1 through 1000. Weights 5, 2, and 1 give those primary selection shares when all three backends are available under smooth weighted Round Robin.

Omit `[health]` to retain the original behavior. An empty `[health]` table enables both active TCP probes and passive dial checks with the following defaults:

| Key | Default | Meaning |
| --- | --- | --- |
| `active` | `true` | Periodic TCP connect probes. Setting it to false keeps passive checks enabled. |
| `interval_ms` | `5000` | Interval between probes of the same backend. Minimum 100 ms. |
| `probe_timeout_ms` | `1000` | Deadline for each probe. Must fit within the interval. |
| `cooldown_ms` | `5000` | Minimum time before an open circuit admits a trial connection. |
| `active_failures` | `2` | Consecutive probe failures that open the circuit. |
| `passive_failures` | `2` | Consecutive forwarding dial failures that open the circuit. |

After cooldown, one active probe or client dial may test that backend. A successful connect closes the circuit. Failed or cancelled trials start another cooldown. A successful TCP handshake shows reachability to the listening socket. Application-level responses and failure attribution after connection establishment are outside these checks. If every backend is unavailable, the proxy promptly closes new client connections. Logs record circuit transitions.

Provision OS file descriptors for the configured cap. Each active forwarding session uses two sockets. Leave room for listeners and runtime overhead. Keep backend addresses separate from every interface that can reach the listener, especially when using a wildcard bind or NAT.

## Run the HTTP reverse proxy

Start the sample fallback upstream in another terminal. Use `python3` on Linux or `py` on Windows.

```sh
python3 -m http.server 9082 --bind 127.0.0.1
```

From the workspace root, validate the example and start the listener:

```sh
cargo run --locked -- check-http
cargo run --locked --release -- run-http
curl http://127.0.0.1:9080/
```

The HTTP commands default to `config/http-example.toml` and accept `--config`. The sample matches `api.local` and the `/api` path to port 9081. That upstream must be running to test `curl -H "Host: api.local" http://127.0.0.1:9080/api`. Other requests use the fallback on port 9082. The selected upstream receives the original path and query.

- Exact host routes take precedence over hostless routes. Within each group, the longest segment-boundary path prefix wins. For example, `/api` matches `/api/items` and excludes `/apix`.
- Set `protocol = "http1"` for a cleartext HTTP/1.1 upstream, or `protocol = "h2c"` for an upstream that accepts HTTP/2 prior knowledge. The HTTP listener accepts both HTTP/1.1 and HTTP/2 prior knowledge on the same socket. It does not negotiate HTTP/2 using an HTTP/1.1 upgrade.
- Use `h2c` with an HTTP/2 client for gRPC. The proxy streams the framed messages and preserves gRPC response trailers. HTTP/1.1 WebSocket upgrades use an `http1` route and are tunneled until close or timeout. HTTP/2 extended CONNECT is outside the current scope. See the HTTPS section to enable downstream TLS.
- Set `upstream` for one destination or `upstreams` for an ordered list on one route. HTTP uses equal-weight Round Robin per request, including keep-alive requests. It does not discover processes or retry a failed HTTP upstream. TCP mode also provides advanced balancing and health checks.
- The upstream receives the original `Host` on HTTP/1.1 and the configured destination as HTTP/2 `:authority`. Supplied forwarding identity headers are stripped. The proxy does not retry application requests.

| HTTP option | Default | Scope |
| --- | --- | --- |
| `max_connections` | 256 | Concurrent downstream connections, including upgraded sockets. |
| `max_in_flight` | 512 | Requests with an active upload, download, or upgrade tunnel. Excess requests receive HTTP 503. |
| `connect_timeout_ms` | 1000 | Upstream TCP dial deadline. |
| `request_timeout_ms` | 30000 | Total request deadline through streaming. Increase it for long-running gRPC calls. |
| `header_timeout_ms` | 5000 | First request deadline and HTTP/1.1 header read deadline. |
| `idle_timeout_ms` | 30000 | Upstream connection pool idle timeout. |
| `drain_timeout_ms` | 10000 | Maximum time to drain downstream connections on shutdown. |
| `tunnel_timeout_ms` | 300000 | Maximum lifetime of an upgraded WebSocket tunnel. |

## Enable HTTPS and management authentication

The existing HTTP configuration continues to work. To test HTTPS from Ubuntu or WSL, create a local certificate in the ignored configuration directory:

```sh
mkdir -p config/local-tls
openssl req -x509 -newkey ec -pkeyopt ec_paramgen_curve:prime256v1 -noenc \
  -days 7 -subj '/CN=localhost' -addext 'subjectAltName=DNS:localhost,IP:127.0.0.1' \
  -keyout config/local-tls/key.pem -out config/local-tls/cert.pem
cargo run --locked -- --config config/https-example.toml check-http
cargo run --locked --release -- --config config/https-example.toml run-http
```

With the example upstream on port 9082, use a separate terminal to verify HTTPS using the generated certificate:

```sh
curl --cacert config/local-tls/cert.pem https://127.0.0.1:9443/
```

Use an appropriate certificate and complete PEM chain for the configured hostname when deploying. TLS terminates at RustBalancer. Routes still use cleartext HTTP/1.1 or h2c on the upstream connection. The listener limits concurrent handshakes and expires incomplete ones. Relative certificate paths are resolved from the TOML file.

The example `[rate_limit]` bucket allows 100 requests per second and a burst of 200 per process. Excess requests get `429 Too Many Requests` and `Retry-After: 1`. Omit the table to disable rate limiting.

The `/_rustbalancer/health` endpoint is disabled by default. To enable it, uncomment the example `[admin]` block and set the token before running the process:

```sh
export RUSTBALANCER_ADMIN_TOKEN="$(openssl rand -hex 32)"
```

For a local authenticated check from the same shell environment, use:

```sh
curl --cacert config/local-tls/cert.pem \
  -H "Authorization: Bearer $RUSTBALANCER_ADMIN_TOKEN" https://127.0.0.1:9443/_rustbalancer/health
```

The endpoint returns `200` with `ok` after authentication and `401` without a valid token. It checks the proxy process only. Admin configuration requires TLS on non-loopback addresses. Keep the token outside TOML and the private key outside Git.

## Run the management dashboard

Start the sample HTTP upstreams in separate terminals on ports 9081, 9082, and 9083.

```sh
python3 -m http.server 9081 --bind 127.0.0.1
python3 -m http.server 9082 --bind 127.0.0.1
python3 -m http.server 9083 --bind 127.0.0.1
```

Then run the following from the repository root:

```sh
export RUSTBALANCER_ADMIN_TOKEN="$(openssl rand -hex 32)"
printf '%s\n' "$RUSTBALANCER_ADMIN_TOKEN"
cargo run --locked --release -- --config config/admin-example.toml run-http
```

Open [the local dashboard](http://127.0.0.1:9090/_rustbalancer/) using username `admin` and the token printed in your terminal as the password. Keep that token local. Send data requests to port 9080. The dashboard refreshes its counters every three seconds and lists every configured target on each route. The sample sends successive requests to ports 9081, 9082, and 9083 in order, then wraps to 9081. The list reflects the loaded configuration, rather than detected running processes. The independent management listener only binds to a loopback address. An `[admin]` table without `listen` keeps the legacy Bearer-only health endpoint on the HTTP listener.

To test route reload, edit `[[routes]]` in the configuration file used by the running process, save it, then click **بازخوانی مسیرها**. The generation number increases after successful validation. Invalid files leave the previous routes active. Write configuration changes atomically when editing through automation. Listener addresses, certificates, admission limits and other startup settings require a restart.

| Management route | Operation |
| --- | --- |
| `GET /_rustbalancer/` | Local dashboard. |
| `GET /_rustbalancer/health` | Process health with Bearer authentication. |
| `GET /_rustbalancer/api/status` | Current generation, route count, uptime and HTTP metrics. |
| `GET /_rustbalancer/api/routes` | Current host, path and upstream configuration. |
| `POST /_rustbalancer/api/reload` | Reload the startup file, requiring `X-RustBalancer-Reload: 1`. |
| `GET /_rustbalancer/metrics` | Prometheus text exposition with Bearer authentication. |

For Prometheus, set the target to the local management address and `metrics_path: /_rustbalancer/metrics`. Configure `authorization.credentials_file` with a secret file containing the management token. These metrics describe the HTTP proxy process. Management traffic is excluded and TCP-mode counters remain in the separate TCP process.

## Verify

For repeatable Load, Stress, 30-minute Soak and per-algorithm TCP benchmarks,
see the [independent performance testing guide](docs/performance-testing.md).
On Windows/WSL run `.\tools\test-performance.ps1 -Suite all -SoakMinutes 30`;
on Linux run `python3 tools/run_performance.py --suite all --soak-minutes 30`.
Each run saves a dated result directory and a readable summary.

The [verification workflow](.github/workflows/verify.yml) runs the Rust quality gates
on Linux and Windows for pushes and pull requests. It also checks the dashboard
JavaScript and exercises the release HTTP proxy against three local backends. A
separate Linux job builds and starts the Docker Compose demo, validates responses
from all three backends, and removes its containers. These smoke tests do not
replace staging validation with the intended production workload.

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
