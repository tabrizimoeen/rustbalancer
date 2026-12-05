# Graph Report - RustBalancer  (2026-12-05)

## Corpus Check
- cluster-only mode — file stats not available

## Summary
- 498 nodes · 1109 edges · 13 communities
- Extraction: 96% EXTRACTED · 4% INFERRED · 0% AMBIGUOUS · INFERRED: 48 edges (avg confidence: 0.84)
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

## God Nodes (most connected - your core abstractions)
1. `timeout()` - 36 edges
2. `ConfigError` - 22 edges
3. `HttpConfig` - 18 edges
4. `HttpConfigError` - 16 edges
5. `BackendHealth` - 16 edges
6. `Balancer` - 15 edges
7. `send()` - 15 edges
8. `SecurityError` - 13 edges
9. `Backend` - 13 edges
10. `Algorithm` - 13 edges

## Surprising Connections (you probably didn't know these)
- `Proxy` --references--> `HttpServerError`  [INFERRED]
  tests/http.rs → crates/lb-proxy/src/lib.rs
- `accept()` --calls--> `timeout()`  [INFERRED]
  tests/tcp.rs → crates/lb-config/src/lib.rs
- `accept_payload()` --calls--> `timeout()`  [INFERRED]
  tests/tcp.rs → crates/lb-config/src/lib.rs
- `active_probe_skips_and_then_restores_a_backend()` --calls--> `timeout()`  [INFERRED]
  tests/tcp.rs → crates/lb-config/src/lib.rs
- `applies_backpressure_until_capacity_becomes_available()` --calls--> `timeout()`  [INFERRED]
  tests/tcp.rs → crates/lb-config/src/lib.rs

## Import Cycles
- 2-file cycle: `crates/lb-config/src/http.rs -> crates/lb-config/src/lib.rs -> crates/lb-config/src/http.rs`

## Communities (13 total, 0 thin omitted)

### Community 0 - "Community 0"
Cohesion: 0.05
Nodes (14): bounded(), BoxError, full(), ProxyBody, TimedBody, sanitize(), tokens(), websocket() (+6 more)

### Community 1 - "Community 1"
Cohesion: 0.05
Nodes (26): Security, Tls, ADMIN_HEALTH_PATH, AdminAuth, admits_burst_and_refills_without_clock_rewind(), Bucket, load_tls(), MAX_PEM_BYTES (+18 more)

### Community 2 - "Community 2"
Cohesion: 0.12
Nodes (23): timeout(), closes_an_idle_connection_before_http_protocol_detection(), Frames, full(), global_rate_limit_rejects_excess_without_touching_upstream(), host_and_path_routes_strip_hop_headers_and_reuse_http1_upstream(), http2_forwards_grpc_frames_and_status_trailers(), idle_tls_handshake_expires_and_releases_its_slot() (+15 more)

### Community 3 - "Community 3"
Cohesion: 0.06
Nodes (32): AdminConfig, HttpConfig, HttpConfigError, AdminPlaintext, Common, Limit, Parse, Rate (+24 more)

### Community 4 - "Community 4"
Cohesion: 0.07
Nodes (33): BACKENDS, Config, ConfigError, Backends, ConnectionLimit, Encoding, MinimumInterval, Parse (+25 more)

### Community 5 - "Community 5"
Cohesion: 0.12
Nodes (22): advances_once_per_connection_and_wraps_candidate_order(), Balancer, balancer(), balances_concurrent_selections(), CandidateOrder, Ranked, Rotated, CLIENT (+14 more)

### Community 6 - "Community 6"
Cohesion: 0.09
Nodes (11): Admission, ConnectionStats, forward(), report_join(), ServerError, Accept, Bind, SessionError (+3 more)

### Community 7 - "Community 7"
Cohesion: 0.07
Nodes (17): AppError, Config, HttpConfig, HttpServer, ListenerAddress, Logging, Server, Signal (+9 more)

### Community 8 - "Community 8"
Cohesion: 0.20
Nodes (16): accept(), accept_payload(), active_probe_skips_and_then_restores_a_backend(), applies_backpressure_until_capacity_becomes_available(), backend(), drain_deadline_cancels_stuck_sessions_and_releases_accounting(), join(), passive_circuit_skips_a_backend_after_the_threshold() (+8 more)

### Community 9 - "Community 9"
Cohesion: 0.14
Nodes (16): allows_one_half_open_attempt_across_observation_sources(), Attempt, BackendHealth, cancelled_and_failed_trials_reopen_the_circuit(), Circuit, Closed, HalfOpen, Open (+8 more)

### Community 10 - "Community 10"
Cohesion: 0.13
Nodes (13): accounting_is_released_on_drop(), Backend, BackendSpec, ConnectionGuard, MAX_BACKENDS, MAX_WEIGHT, RegistryError, Address (+5 more)

### Community 11 - "Community 11"
Cohesion: 0.15
Nodes (12): Protocol, H2c, Http1, Route, RouteError, Count, Duplicate, Host (+4 more)

### Community 12 - "Community 12"
Cohesion: 0.33
Nodes (9): lb-balancing, lb-config, lb-core, lb-health, lb-proxy, lb-routing, lb-security, lb-transport (+1 more)

## Knowledge Gaps
- **60 isolated node(s):** `ReadPem`, `Tls`, `H2c`, `Http1`, `Path` (+55 more)
  These have ≤1 connection - possible missing edges. (Counts symbols only; 143 node(s) total have ≤1 connection when file, concept and rationale nodes are included.)

## Suggested Questions
_Questions this graph is uniquely positioned to answer:_

- **Why does `timeout()` connect `Community 2` to `Community 0`, `Community 3`, `Community 4`, `Community 6`, `Community 8`, `Community 9`?**
  _High betweenness centrality (0.210) - this node is a cross-community bridge._
- **Are the 24 inferred relationships involving `timeout()` (e.g. with `.serve()` and `serve_http()`) actually correct?**
  _`timeout()` has 24 INFERRED edges - model-reasoned connections that need verification._
- **What connects `ReadPem`, `Tls`, `H2c` to the rest of the system?**
  _60 weakly-connected nodes found - possible missing edges._
- **Should `Community 0` be split into smaller, more focused modules?**
  _Cohesion score 0.053208137715179966 - nodes in this community are weakly interconnected._
- **Why does `HttpConfig` connect `Community 3` to `Community 0`, `Community 1`, `Community 2`, `Community 4`, `Community 7`, `Community 11`?**
  _High betweenness centrality (0.084) - this node is a cross-community bridge._
- **Should `Community 1` be split into smaller, more focused modules?**
  _Cohesion score 0.05376972530683811 - nodes in this community are weakly interconnected._
- **Why does `ConfigError` connect `Community 4` to `Community 2`, `Community 10`, `Community 3`?**
  _High betweenness centrality (0.052) - this node is a cross-community bridge._