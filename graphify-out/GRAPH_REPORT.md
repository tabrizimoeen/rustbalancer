# Graph Report - rustbalancer  (2026-12-11)

## Corpus Check
- cluster-only mode — file stats not available

## Summary
- 949 nodes · 2124 edges · 52 communities (42 shown, 10 thin omitted)
- Extraction: 97% EXTRACTED · 3% INFERRED · 0% AMBIGUOUS · INFERRED: 68 edges (avg confidence: 0.83)
- Token cost: 0 input · 0 output

## Graph Freshness
- Built from commit: `04127b88`
- Run `git rev-parse HEAD` and compare to check if the graph is stale.
- Run `graphify update .` after code changes (no API cost).

## Community Hubs (Navigation)
- Community 0
- Community 1
- Community 2
- Community 3
- Community 4
- Community 5
- Community 6
- Community 7
- Community 8
- Community 9
- Community 10
- Community 11
- Community 12
- Community 13
- Community 14
- Community 15
- Community 16
- Community 17
- Community 18
- Community 19
- Community 20
- Community 21
- Community 22
- Community 23
- Community 24
- Community 25
- Community 26
- Community 27
- Community 28
- Community 29
- Community 30
- Community 31
- Community 32
- Community 33
- Community 34
- Community 35
- Community 36
- Community 37
- Community 38
- Community 39
- Community 40
- Community 41
- Community 42
- Community 43
- Community 44
- Community 45
- Community 46
- Community 47
- Community 48
- Community 49

## God Nodes (most connected - your core abstractions)
1. `HttpConfig` - 25 edges
2. `timeout()` - 25 edges
3. `ConfigError` - 22 edges
4. `HttpConfigError` - 19 edges
5. `Metrics` - 19 edges
6. `Balancer` - 16 edges
7. `BackendHealth` - 16 edges
8. `binary()` - 15 edges
9. `Proxy` - 15 edges
10. `main()` - 14 edges

## Surprising Connections (you probably didn't know these)
- `Proxy` --references--> `HttpServerError`  [INFERRED]
  tests/http.rs → crates/lb-proxy/src/lib.rs
- `http2_transfer_observes_completion_after_grpc_trailers()` --references--> `Frames`  [INFERRED]
  crates/lb-proxy/src/telemetry_tests.rs → tests/http.rs
- `Proxy` --references--> `ConnectionStats`  [EXTRACTED]
  tests/tcp.rs → crates/lb-transport/src/lib.rs
- `main()` --indirect_call--> `interrupted()`  [INFERRED]
  tools/benchmark_algorithms.py → tools/endurance_http.py
- `scenario()` --references--> `Router`  [EXTRACTED]
  benches/routing.rs → crates/lb-routing/src/lib.rs

## Import Cycles
- 2-file cycle: `crates/lb-config/src/http.rs -> crates/lb-config/src/lib.rs -> crates/lb-config/src/http.rs`
- 2-file cycle: `crates/lb-metrics/src/lib.rs -> crates/lb-metrics/src/transfer.rs -> crates/lb-metrics/src/lib.rs`

## Communities (52 total, 10 thin omitted)

### Community 0 - "Community 0"
Cohesion: 0.06
Nodes (41): advances_once_per_connection_and_wraps_candidate_order(), Balancer, balancer(), balances_concurrent_selections(), CandidateOrder, Hash, Least, Rotated (+33 more)

### Community 1 - "Community 1"
Cohesion: 0.07
Nodes (29): App, asset(), authenticate(), BackendEntry, BackendSlot, dashboard(), dispatch(), harden() (+21 more)

### Community 2 - "Community 2"
Cohesion: 0.07
Nodes (17): Gauge, Gauge<'a>, Metrics, renders_counter_types_and_releases_live_gauges(), Snapshot, BOUNDS, cancellation_and_timeout_have_distinct_terminal_outcomes(), Dial (+9 more)

### Community 3 - "Community 3"
Cohesion: 0.11
Nodes (23): closes_an_idle_connection_before_http_protocol_detection(), Frames, full(), global_rate_limit_rejects_excess_without_touching_upstream(), host_and_path_routes_strip_hop_headers_and_reuse_http1_upstream(), http2_forwards_grpc_frames_and_status_trailers(), idle_tls_handshake_expires_and_releases_its_slot(), listener() (+15 more)

### Community 4 - "Community 4"
Cohesion: 0.07
Nodes (17): routing(), scenario(), selection(), MAX_PER_ROUTE, MAX_UNIQUE_UPSTREAMS, Route, RouteError, Count (+9 more)

### Community 5 - "Community 5"
Cohesion: 0.06
Nodes (19): AppError, Config, HttpConfig, HttpServer, ListenerAddress, Logging, ReloadPath, Server (+11 more)

### Community 6 - "Community 6"
Cohesion: 0.16
Nodes (12): binary(), interrupted(), aggregate(), bounded_files(), load_child(), main(), measure(), probe() (+4 more)

### Community 7 - "Community 7"
Cohesion: 0.21
Nodes (20): ServerError, Accept, Bind, accept(), accept_payload(), active_probe_skips_and_then_restores_a_backend(), applies_backpressure_until_capacity_becomes_available(), backend() (+12 more)

### Community 8 - "Community 8"
Cohesion: 0.07
Nodes (30): env, name, runs-on, steps, timeout-minutes, COMPOSE_PROJECT_NAME, RUSTBALANCER_PORT, jobs (+22 more)

### Community 9 - "Community 9"
Cohesion: 0.14
Nodes (16): allows_one_half_open_attempt_across_observation_sources(), Attempt, BackendHealth, cancelled_and_failed_trials_reopen_the_circuit(), Circuit, Closed, HalfOpen, Open (+8 more)

### Community 10 - "Community 10"
Cohesion: 0.11
Nodes (8): Admission, ConnectionStats, forward(), report_join(), SessionError, Forward, NoUpstream, TcpServer

### Community 11 - "Community 11"
Cohesion: 0.12
Nodes (17): bearer(), BIN, cli_validates_tokens_and_legacy_health_requires_authentication(), code(), CONFIG, dashboard_is_isolated_and_reload_retains_the_last_valid_routes(), ENV, exchange() (+9 more)

### Community 12 - "Community 12"
Cohesion: 0.16
Nodes (4): main(), render(), main(), FailureReports

### Community 13 - "Community 13"
Cohesion: 0.15
Nodes (3): bounded(), BoxError, TimedBody

### Community 14 - "Community 14"
Cohesion: 0.19
Nodes (14): main(), run(), available_ports(), network_state(), version(), close(), evaluate(), main() (+6 more)

### Community 15 - "Community 15"
Cohesion: 0.21
Nodes (11): timeout(), cancel_before_headers_and_header_timeout_are_not_successes(), cancellation_deadline_and_admission_release_live_gauges(), completed_and_truncated_streams_are_distinct(), headers(), http2_transfer_observes_completion_after_grpc_trailers(), proxy(), request() (+3 more)

### Community 16 - "Community 16"
Cohesion: 0.18
Nodes (9): configurations(), load_worker(), main(), read_response(), run_benchmark(), run_load(), running(), wait_ready() (+1 more)

### Community 17 - "Community 17"
Cohesion: 0.12
Nodes (17): HttpConfigError, AdminAddress, AdminNonLoopback, AdminPlaintext, Common, Limit, Parse, Rate (+9 more)

### Community 18 - "Community 18"
Cohesion: 0.14
Nodes (6): ADMIN_HEALTH_PATH, admits_burst_and_refills_without_clock_rewind(), Bucket, MAX_PEM_BYTES, NANOS_PER_TOKEN, RateLimiter

### Community 19 - "Community 19"
Cohesion: 0.17
Nodes (10): AdminConfig, RawConfig, RawHttp, RawProtocol, H2c, Http1, RawRateLimit, RawRoute (+2 more)

### Community 20 - "Community 20"
Cohesion: 0.14
Nodes (7): BACKENDS, MAX_CONNECTIONS, MAX_TIMEOUT_MS, RawBackend, RawConfig, RawHealth, RawTcp

### Community 22 - "Community 22"
Cohesion: 0.18
Nodes (7): HttpServer, HttpServerError, Accept, AdminNonLoopback, AdminPlaintext, Bind, Security

### Community 23 - "Community 23"
Cohesion: 0.13
Nodes (3): histogram(), Cancellation, ProtocolResults

### Community 24 - "Community 24"
Cohesion: 0.15
Nodes (12): ConfigError, Backends, ConnectionLimit, Encoding, MinimumInterval, Parse, ProbeInterval, Read (+4 more)

### Community 26 - "Community 26"
Cohesion: 0.27
Nodes (6): Config, SelfProxy, defaults_are_usable(), parses_phase_three_options_and_rejects_bad_health_settings(), TcpConfig, validates_shipped_example()

### Community 27 - "Community 27"
Cohesion: 0.27
Nodes (8): load_tls(), read_pem(), SecurityError, AdminToken, MissingKey, PemTooLarge, ReadPem, Tls

### Community 28 - "Community 28"
Cohesion: 0.33
Nodes (11): lb-admin, lb-balancing, lb-config, lb-core, lb-health, lb-metrics, lb-proxy, lb-routing (+3 more)

### Community 29 - "Community 29"
Cohesion: 0.20
Nodes (9): services, x-backend, cap_drop, image, network_mode, read_only, security_opt, user (+1 more)

### Community 31 - "Community 31"
Cohesion: 0.42
Nodes (4): full(), ProxyBody, message(), request_authority()

### Community 32 - "Community 32"
Cohesion: 0.33
Nodes (6): bars(), main(), num(), read(), render(), table()

### Community 33 - "Community 33"
Cohesion: 0.22
Nodes (9): cap_drop, command, image, network_mode, read_only, security_opt, user, volumes (+1 more)

### Community 34 - "Community 34"
Cohesion: 0.22
Nodes (9): cap_drop, command, image, network_mode, read_only, security_opt, user, volumes (+1 more)

### Community 35 - "Community 35"
Cohesion: 0.22
Nodes (9): cap_drop, command, image, network_mode, read_only, security_opt, user, volumes (+1 more)

### Community 37 - "Community 37"
Cohesion: 0.25
Nodes (8): build, cap_drop, init, ports, read_only, security_opt, stop_grace_period, proxy

### Community 38 - "Community 38"
Cohesion: 0.43
Nodes (3): sanitize(), tokens(), websocket()

### Community 39 - "Community 39"
Cohesion: 0.32
Nodes (3): Proxy, serve_connection(), serve_http()

### Community 40 - "Community 40"
Cohesion: 0.36
Nodes (7): data(), notice, number, refresh(), reload, renderRoutes(), routeTable

### Community 41 - "Community 41"
Cohesion: 0.29
Nodes (7): RawAlgorithm, ConsistentHash, IpHash, LeastConnections, RoundRobin, SmoothWeightedRoundRobin, WeightedLeastConnections

### Community 43 - "Community 43"
Cohesion: 0.53
Nodes (3): main(), handler(), serve_connection()

### Community 44 - "Community 44"
Cohesion: 0.33
Nodes (6): interval, retries, start_period, test, timeout, healthcheck

### Community 45 - "Community 45"
Cohesion: 0.40
Nodes (5): environment, environment, environment, PYTHONDONTWRITEBYTECODE, environment

### Community 46 - "Community 46"
Cohesion: 0.40
Nodes (3): HttpConfig, RateLimitConfig, TlsConfig

## Knowledge Gaps
- **70 isolated node(s):** `Hash`, `Least`, `Candidates<'a>`, `ConsistentHash`, `IpHash` (+65 more)
  These have ≤1 connection - possible missing edges. (Counts symbols only; 298 node(s) total have ≤1 connection when file, concept and rationale nodes are included.)
- **10 thin communities (<3 nodes) omitted from report** — run `graphify query` to explore isolated nodes.

## Suggested Questions
_Questions this graph is uniquely positioned to answer:_

- **Why does `HttpConfig` connect `Community 46` to `Community 1`, `Community 3`, `Community 4`, `Community 5`, `Community 39`, `Community 42`, `Community 17`, `Community 19`, `Community 20`, `Community 21`, `Community 22`, `Community 27`?**
  _High betweenness centrality (0.091) - this node is a cross-community bridge._
- **Are the 13 inferred relationships involving `timeout()` (e.g. with `.parse()` and `serve()`) actually correct?**
  _`timeout()` has 13 INFERRED edges - model-reasoned connections that need verification._
- **What connects `Hash`, `Least`, `Candidates<'a>` to the rest of the system?**
  _70 weakly-connected nodes found - possible missing edges._
- **Should `Community 0` be split into smaller, more focused modules?**
  _Cohesion score 0.06116700201207243 - nodes in this community are weakly interconnected._
- **Why does `timeout()` connect `Community 15` to `Community 3`, `Community 39`, `Community 7`, `Community 9`, `Community 10`, `Community 17`, `Community 19`, `Community 20`, `Community 21`, `Community 22`, `Community 24`, `Community 26`, `Community 30`?**
  _High betweenness centrality (0.070) - this node is a cross-community bridge._
- **Should `Community 1` be split into smaller, more focused modules?**
  _Cohesion score 0.07305669199298656 - nodes in this community are weakly interconnected._
- **Why does `Protocol` connect `Community 1` to `Community 19`, `Community 4`, `Community 21`?**
  _High betweenness centrality (0.032) - this node is a cross-community bridge._