# Graph Report - RustBalancer  (2026-12-05)

## Corpus Check
- cluster-only mode — file stats not available

## Summary
- 711 nodes · 1471 edges · 28 communities
- Extraction: 98% EXTRACTED · 2% INFERRED · 0% AMBIGUOUS · INFERRED: 33 edges (avg confidence: 0.83)
- Token cost: 0 input · 0 output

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

## God Nodes (most connected - your core abstractions)
1. `HttpConfig` - 24 edges
2. `ConfigError` - 22 edges
3. `HttpConfigError` - 19 edges
4. `timeout()` - 18 edges
5. `BackendHealth` - 16 edges
6. `Proxy` - 15 edges
7. `Balancer` - 15 edges
8. `HttpServerError` - 14 edges
9. `AdminAuth` - 14 edges
10. `AppError` - 14 edges

## Surprising Connections (you probably didn't know these)
- `Proxy` --references--> `HttpServerError`  [INFERRED]
  tests/http.rs → crates/lb-proxy/src/lib.rs
- `Proxy` --references--> `ConnectionStats`  [EXTRACTED]
  tests/tcp.rs → crates/lb-transport/src/lib.rs
- `join()` --references--> `ServerError`  [EXTRACTED]
  tests/tcp.rs → crates/lb-transport/src/lib.rs
- `Proxy` --references--> `ServerError`  [EXTRACTED]
  tests/tcp.rs → crates/lb-transport/src/lib.rs
- `scenario()` --references--> `Router`  [EXTRACTED]
  benches/routing.rs → crates/lb-routing/src/lib.rs

## Import Cycles
- 2-file cycle: `crates/lb-config/src/http.rs -> crates/lb-config/src/lib.rs -> crates/lb-config/src/http.rs`

## Communities (28 total, 0 thin omitted)

### Community 0 - "Community 0"
Cohesion: 0.05
Nodes (16): accept(), serve(), bounded(), BoxError, full(), ProxyBody, TimedBody, sanitize() (+8 more)

### Community 1 - "Community 1"
Cohesion: 0.07
Nodes (36): advances_once_per_connection_and_wraps_candidate_order(), Balancer, balancer(), balances_concurrent_selections(), CandidateOrder, Ranked, Rotated, CLIENT (+28 more)

### Community 2 - "Community 2"
Cohesion: 0.11
Nodes (23): closes_an_idle_connection_before_http_protocol_detection(), Frames, full(), global_rate_limit_rejects_excess_without_touching_upstream(), host_and_path_routes_strip_hop_headers_and_reuse_http1_upstream(), http2_forwards_grpc_frames_and_status_trailers(), idle_tls_handshake_expires_and_releases_its_slot(), listener() (+15 more)

### Community 3 - "Community 3"
Cohesion: 0.08
Nodes (23): App, asset(), authenticate(), dashboard(), dispatch(), harden(), Management, metrics() (+15 more)

### Community 4 - "Community 4"
Cohesion: 0.08
Nodes (19): routing(), scenario(), MAX_PER_ROUTE, MAX_UNIQUE_UPSTREAMS, Protocol, H2c, Http1, Route (+11 more)

### Community 5 - "Community 5"
Cohesion: 0.10
Nodes (14): available_ports(), binary(), configurations(), load_worker(), main(), read_response(), run_benchmark(), run_load() (+6 more)

### Community 6 - "Community 6"
Cohesion: 0.09
Nodes (16): Security, Tls, ADMIN_HEALTH_PATH, admits_burst_and_refills_without_clock_rewind(), Bucket, load_tls(), MAX_PEM_BYTES, NANOS_PER_TOKEN (+8 more)

### Community 7 - "Community 7"
Cohesion: 0.09
Nodes (11): Admission, ConnectionStats, forward(), report_join(), ServerError, Accept, Bind, SessionError (+3 more)

### Community 8 - "Community 8"
Cohesion: 0.07
Nodes (18): AppError, Config, HttpConfig, HttpServer, ListenerAddress, Logging, ReloadPath, Server (+10 more)

### Community 9 - "Community 9"
Cohesion: 0.20
Nodes (16): accept(), accept_payload(), active_probe_skips_and_then_restores_a_backend(), applies_backpressure_until_capacity_becomes_available(), backend(), drain_deadline_cancels_stuck_sessions_and_releases_accounting(), join(), passive_circuit_skips_a_backend_after_the_threshold() (+8 more)

### Community 10 - "Community 10"
Cohesion: 0.14
Nodes (16): allows_one_half_open_attempt_across_observation_sources(), Attempt, BackendHealth, cancelled_and_failed_trials_reopen_the_circuit(), Circuit, Closed, HalfOpen, Open (+8 more)

### Community 11 - "Community 11"
Cohesion: 0.11
Nodes (17): AdminConfig, HttpConfig, RateLimitConfig, RawConfig, RawHttp, RawProtocol, H2c, Http1 (+9 more)

### Community 12 - "Community 12"
Cohesion: 0.11
Nodes (17): bearer(), BIN, cli_validates_tokens_and_legacy_health_requires_authentication(), code(), CONFIG, dashboard_is_isolated_and_reload_retains_the_last_valid_routes(), ENV, exchange() (+9 more)

### Community 13 - "Community 13"
Cohesion: 0.10
Nodes (13): BACKENDS, MAX_TIMEOUT_MS, RawAlgorithm, ConsistentHash, IpHash, LeastConnections, RoundRobin, SmoothWeightedRoundRobin (+5 more)

### Community 14 - "Community 14"
Cohesion: 0.19
Nodes (5): Gauge, Gauge<'a>, Metrics, renders_counter_types_and_releases_live_gauges(), Snapshot

### Community 15 - "Community 15"
Cohesion: 0.18
Nodes (7): HttpServer, HttpServerError, Accept, AdminNonLoopback, AdminPlaintext, Bind, Security

### Community 16 - "Community 16"
Cohesion: 0.16
Nodes (13): HttpConfigError, AdminAddress, AdminNonLoopback, AdminPlaintext, Common, Limit, Parse, Rate (+5 more)

### Community 17 - "Community 17"
Cohesion: 0.16
Nodes (13): ConfigError, Backends, ConnectionLimit, Encoding, MinimumInterval, Parse, ProbeInterval, Read (+5 more)

### Community 18 - "Community 18"
Cohesion: 0.27
Nodes (7): Config, SelfProxy, defaults_are_usable(), parses_phase_three_options_and_rejects_bad_health_settings(), read_config(), TcpConfig, validates_shipped_example()

### Community 19 - "Community 19"
Cohesion: 0.33
Nodes (11): lb-admin, lb-balancing, lb-config, lb-core, lb-health, lb-metrics, lb-proxy, lb-routing (+3 more)

### Community 20 - "Community 20"
Cohesion: 0.20
Nodes (9): services, x-backend, cap_drop, image, network_mode, read_only, security_opt, user (+1 more)

### Community 21 - "Community 21"
Cohesion: 0.22
Nodes (9): cap_drop, command, image, network_mode, read_only, security_opt, user, volumes (+1 more)

### Community 22 - "Community 22"
Cohesion: 0.22
Nodes (9): cap_drop, command, image, network_mode, read_only, security_opt, user, volumes (+1 more)

### Community 23 - "Community 23"
Cohesion: 0.22
Nodes (9): cap_drop, command, image, network_mode, read_only, security_opt, user, volumes (+1 more)

### Community 24 - "Community 24"
Cohesion: 0.25
Nodes (8): build, cap_drop, init, ports, read_only, security_opt, stop_grace_period, proxy

### Community 25 - "Community 25"
Cohesion: 0.36
Nodes (7): data(), notice, number, refresh(), reload, renderRoutes(), routeTable

### Community 26 - "Community 26"
Cohesion: 0.33
Nodes (6): interval, retries, start_period, test, timeout, healthcheck

### Community 27 - "Community 27"
Cohesion: 0.40
Nodes (5): environment, environment, environment, PYTHONDONTWRITEBYTECODE, environment

## Knowledge Gaps
- **66 isolated node(s):** `ConsistentHash`, `IpHash`, `LeastConnections`, `RoundRobin`, `SmoothWeightedRoundRobin` (+61 more)
  These have ≤1 connection - possible missing edges. (Counts symbols only; 234 node(s) total have ≤1 connection when file, concept and rationale nodes are included.)

## Suggested Questions
_Questions this graph is uniquely positioned to answer:_

- **Why does `HttpConfig` connect `Community 11` to `Community 0`, `Community 2`, `Community 3`, `Community 4`, `Community 6`, `Community 8`, `Community 13`, `Community 15`, `Community 16`?**
  _High betweenness centrality (0.113) - this node is a cross-community bridge._
- **Are the 6 inferred relationships involving `timeout()` (e.g. with `.parse()` and `serve()`) actually correct?**
  _`timeout()` has 6 INFERRED edges - model-reasoned connections that need verification._
- **What connects `ConsistentHash`, `IpHash`, `LeastConnections` to the rest of the system?**
  _66 weakly-connected nodes found - possible missing edges._
- **Should `Community 0` be split into smaller, more focused modules?**
  _Cohesion score 0.050580997949419004 - nodes in this community are weakly interconnected._
- **Why does `timeout()` connect `Community 17` to `Community 0`, `Community 2`, `Community 7`, `Community 9`, `Community 10`, `Community 11`, `Community 13`, `Community 15`, `Community 16`, `Community 18`?**
  _High betweenness centrality (0.090) - this node is a cross-community bridge._
- **Should `Community 1` be split into smaller, more focused modules?**
  _Cohesion score 0.06768905341089371 - nodes in this community are weakly interconnected._
- **Why does `ConfigError` connect `Community 17` to `Community 1`, `Community 11`, `Community 13`, `Community 16`, `Community 18`?**
  _High betweenness centrality (0.032) - this node is a cross-community bridge._