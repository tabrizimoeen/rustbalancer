# Graph Report - RustBalancer  (2026-12-05)

## Corpus Check
- cluster-only mode — file stats not available

## Summary
- 602 nodes · 1339 edges · 20 communities
- Extraction: 96% EXTRACTED · 4% INFERRED · 0% AMBIGUOUS · INFERRED: 50 edges (avg confidence: 0.84)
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

## God Nodes (most connected - your core abstractions)
1. `timeout()` - 38 edges
2. `HttpConfig` - 24 edges
3. `ConfigError` - 22 edges
4. `HttpConfigError` - 18 edges
5. `BackendHealth` - 16 edges
6. `Proxy` - 15 edges
7. `Balancer` - 15 edges
8. `send()` - 15 edges
9. `HttpServerError` - 14 edges
10. `AdminAuth` - 14 edges

## Surprising Connections (you probably didn't know these)
- `Proxy` --references--> `HttpServerError`  [INFERRED]
  tests/http.rs → crates/lb-proxy/src/lib.rs
- `closes_an_idle_connection_before_http_protocol_detection()` --calls--> `timeout()`  [INFERRED]
  tests/http.rs → crates/lb-config/src/lib.rs
- `idle_tls_handshake_expires_and_releases_its_slot()` --calls--> `timeout()`  [INFERRED]
  tests/http.rs → crates/lb-config/src/lib.rs
- `never_replays_a_post_that_the_upstream_consumed()` --calls--> `timeout()`  [INFERRED]
  tests/http.rs → crates/lb-config/src/lib.rs
- `read_head()` --calls--> `timeout()`  [INFERRED]
  tests/http.rs → crates/lb-config/src/lib.rs

## Import Cycles
- 2-file cycle: `crates/lb-config/src/http.rs -> crates/lb-config/src/lib.rs -> crates/lb-config/src/http.rs`

## Communities (20 total, 0 thin omitted)

### Community 0 - "Community 0"
Cohesion: 0.05
Nodes (16): accept(), serve(), bounded(), BoxError, full(), ProxyBody, TimedBody, sanitize() (+8 more)

### Community 1 - "Community 1"
Cohesion: 0.07
Nodes (36): advances_once_per_connection_and_wraps_candidate_order(), Balancer, balancer(), balances_concurrent_selections(), CandidateOrder, Ranked, Rotated, CLIENT (+28 more)

### Community 2 - "Community 2"
Cohesion: 0.09
Nodes (23): Process, closes_an_idle_connection_before_http_protocol_detection(), Frames, full(), global_rate_limit_rejects_excess_without_touching_upstream(), host_and_path_routes_strip_hop_headers_and_reuse_http1_upstream(), http2_forwards_grpc_frames_and_status_trailers(), idle_tls_handshake_expires_and_releases_its_slot() (+15 more)

### Community 3 - "Community 3"
Cohesion: 0.08
Nodes (19): Security, Tls, ADMIN_HEALTH_PATH, AdminAuth, admits_burst_and_refills_without_clock_rewind(), Bucket, load_tls(), MAX_PEM_BYTES (+11 more)

### Community 4 - "Community 4"
Cohesion: 0.10
Nodes (20): App, asset(), authenticate(), dashboard(), dispatch(), harden(), Management, metrics() (+12 more)

### Community 5 - "Community 5"
Cohesion: 0.19
Nodes (20): timeout(), ServerError, Accept, Bind, accept(), accept_payload(), active_probe_skips_and_then_restores_a_backend(), applies_backpressure_until_capacity_becomes_available() (+12 more)

### Community 6 - "Community 6"
Cohesion: 0.07
Nodes (18): AppError, Config, HttpConfig, HttpServer, ListenerAddress, Logging, ReloadPath, Server (+10 more)

### Community 7 - "Community 7"
Cohesion: 0.13
Nodes (16): allows_one_half_open_attempt_across_observation_sources(), Attempt, BackendHealth, cancelled_and_failed_trials_reopen_the_circuit(), Circuit, Closed, HalfOpen, Open (+8 more)

### Community 8 - "Community 8"
Cohesion: 0.10
Nodes (10): Config, TcpConfig, Admission, ConnectionStats, forward(), report_join(), SessionError, Forward (+2 more)

### Community 9 - "Community 9"
Cohesion: 0.12
Nodes (16): bearer(), BIN, cli_validates_tokens_and_legacy_health_requires_authentication(), code(), CONFIG, dashboard_is_isolated_and_reload_retains_the_last_valid_routes(), ENV, exchange() (+8 more)

### Community 10 - "Community 10"
Cohesion: 0.11
Nodes (15): BACKENDS, MAX_CONFIG_BYTES, MAX_CONNECTIONS, MAX_TIMEOUT_MS, RawAlgorithm, ConsistentHash, IpHash, LeastConnections (+7 more)

### Community 11 - "Community 11"
Cohesion: 0.14
Nodes (12): Protocol, H2c, Http1, Route, RouteError, Count, Duplicate, Host (+4 more)

### Community 12 - "Community 12"
Cohesion: 0.14
Nodes (9): AdminConfig, RawConfig, RawHttp, RawProtocol, H2c, Http1, RawRateLimit, RawRoute (+1 more)

### Community 13 - "Community 13"
Cohesion: 0.15
Nodes (10): HttpConfig, RateLimitConfig, TlsConfig, HttpServer, HttpServerError, Accept, AdminNonLoopback, AdminPlaintext (+2 more)

### Community 14 - "Community 14"
Cohesion: 0.19
Nodes (5): Gauge, Gauge<'a>, Metrics, renders_counter_types_and_releases_live_gauges(), Snapshot

### Community 15 - "Community 15"
Cohesion: 0.13
Nodes (13): ConfigError, Backends, ConnectionLimit, Encoding, MinimumInterval, Parse, ProbeInterval, Read (+5 more)

### Community 16 - "Community 16"
Cohesion: 0.15
Nodes (14): HttpConfigError, AdminAddress, AdminNonLoopback, AdminPlaintext, Common, Limit, Parse, Rate (+6 more)

### Community 17 - "Community 17"
Cohesion: 0.33
Nodes (11): lb-admin, lb-balancing, lb-config, lb-core, lb-health, lb-metrics, lb-proxy, lb-routing (+3 more)

### Community 18 - "Community 18"
Cohesion: 0.36
Nodes (7): data(), notice, number, refresh(), reload, renderRoutes(), routeTable

### Community 19 - "Community 19"
Cohesion: 0.47
Nodes (4): SelfProxy, defaults_are_usable(), parses_phase_three_options_and_rejects_bad_health_settings(), validates_shipped_example()

## Knowledge Gaps
- **64 isolated node(s):** `ConsistentHash`, `IpHash`, `LeastConnections`, `RoundRobin`, `SmoothWeightedRoundRobin` (+59 more)
  These have ≤1 connection - possible missing edges. (Counts symbols only; 171 node(s) total have ≤1 connection when file, concept and rationale nodes are included.)

## Suggested Questions
_Questions this graph is uniquely positioned to answer:_

- **Why does `timeout()` connect `Community 5` to `Community 0`, `Community 2`, `Community 7`, `Community 8`, `Community 10`, `Community 12`, `Community 13`, `Community 15`, `Community 16`, `Community 19`?**
  _High betweenness centrality (0.168) - this node is a cross-community bridge._
- **Are the 25 inferred relationships involving `timeout()` (e.g. with `serve()` and `.serve()`) actually correct?**
  _`timeout()` has 25 INFERRED edges - model-reasoned connections that need verification._
- **What connects `ConsistentHash`, `IpHash`, `LeastConnections` to the rest of the system?**
  _64 weakly-connected nodes found - possible missing edges._
- **Should `Community 0` be split into smaller, more focused modules?**
  _Cohesion score 0.051929824561403506 - nodes in this community are weakly interconnected._
- **Why does `HttpConfig` connect `Community 13` to `Community 0`, `Community 2`, `Community 3`, `Community 4`, `Community 6`, `Community 10`, `Community 11`, `Community 12`, `Community 15`, `Community 16`?**
  _High betweenness centrality (0.115) - this node is a cross-community bridge._
- **Should `Community 1` be split into smaller, more focused modules?**
  _Cohesion score 0.07062146892655367 - nodes in this community are weakly interconnected._
- **Why does `ConfigError` connect `Community 15` to `Community 1`, `Community 5`, `Community 10`, `Community 12`, `Community 16`, `Community 19`?**
  _High betweenness centrality (0.042) - this node is a cross-community bridge._