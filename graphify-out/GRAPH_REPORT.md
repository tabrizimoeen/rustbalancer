# Graph Report - RustBalancer  (2026-12-05)

## Corpus Check
- cluster-only mode — file stats not available

## Summary
- 411 nodes · 914 edges · 17 communities
- Extraction: 96% EXTRACTED · 4% INFERRED · 0% AMBIGUOUS · INFERRED: 39 edges (avg confidence: 0.83)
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

## God Nodes (most connected - your core abstractions)
1. `timeout()` - 33 edges
2. `ConfigError` - 22 edges
3. `BackendHealth` - 16 edges
4. `Balancer` - 15 edges
5. `send()` - 14 edges
6. `Algorithm` - 13 edges
7. `AppError` - 13 edges
8. `Backend` - 13 edges
9. `HttpConfigError` - 12 edges
10. `ConnectionStats` - 12 edges

## Surprising Connections (you probably didn't know these)
- `Proxy` --references--> `HttpServerError`  [INFERRED]
  tests/http.rs → crates/lb-proxy/src/lib.rs
- `closes_an_idle_connection_before_http_protocol_detection()` --calls--> `timeout()`  [INFERRED]
  tests/http.rs → crates/lb-config/src/lib.rs
- `never_replays_a_post_that_the_upstream_consumed()` --calls--> `timeout()`  [INFERRED]
  tests/http.rs → crates/lb-config/src/lib.rs
- `read_head()` --calls--> `timeout()`  [INFERRED]
  tests/http.rs → crates/lb-config/src/lib.rs
- `response_body_streams_before_upstream_finishes_and_expires_at_deadline()` --calls--> `timeout()`  [INFERRED]
  tests/http.rs → crates/lb-config/src/lib.rs

## Import Cycles
- 2-file cycle: `crates/lb-config/src/http.rs -> crates/lb-config/src/lib.rs -> crates/lb-config/src/http.rs`

## Communities (17 total, 0 thin omitted)

### Community 0 - "Community 0"
Cohesion: 0.06
Nodes (14): full(), ProxyBody, sanitize(), tokens(), websocket(), HttpServer, HttpServerError, Accept (+6 more)

### Community 1 - "Community 1"
Cohesion: 0.13
Nodes (18): closes_an_idle_connection_before_http_protocol_detection(), Frames, full(), host_and_path_routes_strip_hop_headers_and_reuse_http1_upstream(), http2_forwards_grpc_frames_and_status_trailers(), listener(), maps_missing_route_unreachable_upstream_and_response_head_timeout(), never_replays_a_post_that_the_upstream_consumed() (+10 more)

### Community 2 - "Community 2"
Cohesion: 0.12
Nodes (22): advances_once_per_connection_and_wraps_candidate_order(), Balancer, balancer(), balances_concurrent_selections(), CandidateOrder, Ranked, Rotated, CLIENT (+14 more)

### Community 3 - "Community 3"
Cohesion: 0.09
Nodes (13): Config, TcpConfig, Admission, ConnectionStats, forward(), report_join(), ServerError, Accept (+5 more)

### Community 4 - "Community 4"
Cohesion: 0.12
Nodes (16): allows_one_half_open_attempt_across_observation_sources(), Attempt, BackendHealth, cancelled_and_failed_trials_reopen_the_circuit(), Circuit, Closed, HalfOpen, Open (+8 more)

### Community 5 - "Community 5"
Cohesion: 0.07
Nodes (17): AppError, Config, HttpConfig, HttpServer, ListenerAddress, Logging, Server, Signal (+9 more)

### Community 6 - "Community 6"
Cohesion: 0.25
Nodes (17): timeout(), accept(), accept_payload(), active_probe_skips_and_then_restores_a_backend(), applies_backpressure_until_capacity_becomes_available(), backend(), drain_deadline_cancels_stuck_sessions_and_releases_accounting(), join() (+9 more)

### Community 7 - "Community 7"
Cohesion: 0.13
Nodes (14): accounting_is_released_on_drop(), Backend, BackendRegistry, BackendSpec, ConnectionGuard, MAX_BACKENDS, MAX_WEIGHT, RegistryError (+6 more)

### Community 8 - "Community 8"
Cohesion: 0.15
Nodes (3): bounded(), BoxError, TimedBody

### Community 9 - "Community 9"
Cohesion: 0.15
Nodes (13): HttpConfig, Protocol, H2c, Http1, Route, RouteError, Count, Duplicate (+5 more)

### Community 10 - "Community 10"
Cohesion: 0.15
Nodes (6): BACKENDS, MAX_TIMEOUT_MS, RawBackend, RawConfig, RawHealth, RawTcp

### Community 11 - "Community 11"
Cohesion: 0.17
Nodes (8): RawConfig, RawHttp, RawProtocol, H2c, Http1, RawRoute, MAX_CONFIG_BYTES, MAX_CONNECTIONS

### Community 12 - "Community 12"
Cohesion: 0.15
Nodes (12): ConfigError, Backends, ConnectionLimit, Encoding, MinimumInterval, Parse, ProbeInterval, Read (+4 more)

### Community 13 - "Community 13"
Cohesion: 0.24
Nodes (8): HttpConfigError, Common, Limit, Parse, Routes, SelfProxy, sample_is_valid_and_routes_to_two_targets(), read_config()

### Community 14 - "Community 14"
Cohesion: 0.39
Nodes (8): lb-balancing, lb-config, lb-core, lb-health, lb-proxy, lb-routing, lb-transport, load-balancer

### Community 15 - "Community 15"
Cohesion: 0.29
Nodes (7): RawAlgorithm, ConsistentHash, IpHash, LeastConnections, RoundRobin, SmoothWeightedRoundRobin, WeightedLeastConnections

### Community 16 - "Community 16"
Cohesion: 0.47
Nodes (4): SelfProxy, defaults_are_usable(), parses_phase_three_options_and_rejects_bad_health_settings(), validates_shipped_example()

## Knowledge Gaps
- **51 isolated node(s):** `Accept`, `Bind`, `H2c`, `Http1`, `Backends` (+46 more)
  These have ≤1 connection - possible missing edges. (Counts symbols only; 114 node(s) total have ≤1 connection when file, concept and rationale nodes are included.)

## Suggested Questions
_Questions this graph is uniquely positioned to answer:_

- **Why does `timeout()` connect `Community 6` to `Community 0`, `Community 1`, `Community 3`, `Community 4`, `Community 10`, `Community 11`, `Community 12`, `Community 13`, `Community 16`?**
  _High betweenness centrality (0.242) - this node is a cross-community bridge._
- **Are the 21 inferred relationships involving `timeout()` (e.g. with `.serve()` and `serve_connection()`) actually correct?**
  _`timeout()` has 21 INFERRED edges - model-reasoned connections that need verification._
- **What connects `Accept`, `Bind`, `H2c` to the rest of the system?**
  _51 weakly-connected nodes found - possible missing edges._
- **Should `Community 0` be split into smaller, more focused modules?**
  _Cohesion score 0.06359189378057302 - nodes in this community are weakly interconnected._
- **Why does `HttpConfig` connect `Community 9` to `Community 0`, `Community 1`, `Community 5`, `Community 10`, `Community 11`, `Community 13`?**
  _High betweenness centrality (0.071) - this node is a cross-community bridge._
- **Should `Community 1` be split into smaller, more focused modules?**
  _Cohesion score 0.12846068660022147 - nodes in this community are weakly interconnected._
- **Why does `ConfigError` connect `Community 12` to `Community 6`, `Community 7`, `Community 10`, `Community 11`, `Community 13`, `Community 16`?**
  _High betweenness centrality (0.062) - this node is a cross-community bridge._