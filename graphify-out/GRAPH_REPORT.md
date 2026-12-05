# Graph Report - RustBalancer  (2026-12-05)

## Corpus Check
- cluster-only mode — file stats not available

## Summary
- 612 nodes · 1362 edges · 26 communities (24 shown, 2 thin omitted)
- Extraction: 96% EXTRACTED · 4% INFERRED · 0% AMBIGUOUS · INFERRED: 52 edges (avg confidence: 0.84)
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

## God Nodes (most connected - your core abstractions)
1. `timeout()` - 39 edges
2. `HttpConfig` - 24 edges
3. `ConfigError` - 22 edges
4. `HttpConfigError` - 19 edges
5. `BackendHealth` - 16 edges
6. `Balancer` - 15 edges
7. `Proxy` - 15 edges
8. `send()` - 15 edges
9. `HttpServerError` - 14 edges
10. `AdminAuth` - 14 edges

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

## Communities (26 total, 2 thin omitted)

### Community 0 - "Community 0"
Cohesion: 0.07
Nodes (36): advances_once_per_connection_and_wraps_candidate_order(), Balancer, balancer(), balances_concurrent_selections(), CandidateOrder, Ranked, Rotated, CLIENT (+28 more)

### Community 1 - "Community 1"
Cohesion: 0.12
Nodes (24): timeout(), closes_an_idle_connection_before_http_protocol_detection(), Frames, full(), global_rate_limit_rejects_excess_without_touching_upstream(), host_and_path_routes_strip_hop_headers_and_reuse_http1_upstream(), http2_forwards_grpc_frames_and_status_trailers(), idle_tls_handshake_expires_and_releases_its_slot() (+16 more)

### Community 2 - "Community 2"
Cohesion: 0.08
Nodes (19): Security, Tls, ADMIN_HEALTH_PATH, AdminAuth, admits_burst_and_refills_without_clock_rewind(), Bucket, load_tls(), MAX_PEM_BYTES (+11 more)

### Community 3 - "Community 3"
Cohesion: 0.10
Nodes (20): App, asset(), authenticate(), dashboard(), dispatch(), harden(), Management, metrics() (+12 more)

### Community 4 - "Community 4"
Cohesion: 0.18
Nodes (19): ServerError, Accept, Bind, accept(), accept_payload(), active_probe_skips_and_then_restores_a_backend(), applies_backpressure_until_capacity_becomes_available(), backend() (+11 more)

### Community 5 - "Community 5"
Cohesion: 0.10
Nodes (17): MAX_PER_ROUTE, MAX_UNIQUE_UPSTREAMS, Protocol, H2c, Http1, Route, RouteError, Count (+9 more)

### Community 6 - "Community 6"
Cohesion: 0.07
Nodes (18): AppError, Config, HttpConfig, HttpServer, ListenerAddress, Logging, ReloadPath, Server (+10 more)

### Community 7 - "Community 7"
Cohesion: 0.10
Nodes (17): bearer(), BIN, cli_validates_tokens_and_legacy_health_requires_authentication(), code(), CONFIG, dashboard_is_isolated_and_reload_retains_the_last_valid_routes(), ENV, exchange() (+9 more)

### Community 8 - "Community 8"
Cohesion: 0.14
Nodes (16): allows_one_half_open_attempt_across_observation_sources(), Attempt, BackendHealth, cancelled_and_failed_trials_reopen_the_circuit(), Circuit, Closed, HalfOpen, Open (+8 more)

### Community 9 - "Community 9"
Cohesion: 0.10
Nodes (8): Admission, ConnectionStats, forward(), report_join(), SessionError, Forward, NoUpstream, TcpServer

### Community 10 - "Community 10"
Cohesion: 0.14
Nodes (3): bounded(), BoxError, TimedBody

### Community 11 - "Community 11"
Cohesion: 0.13
Nodes (13): AdminConfig, RateLimitConfig, RawConfig, RawHttp, RawProtocol, H2c, Http1, RawRateLimit (+5 more)

### Community 12 - "Community 12"
Cohesion: 0.18
Nodes (8): HttpConfig, HttpServer, HttpServerError, Accept, AdminNonLoopback, AdminPlaintext, Bind, Security

### Community 13 - "Community 13"
Cohesion: 0.12
Nodes (17): HttpConfigError, AdminAddress, AdminNonLoopback, AdminPlaintext, Common, Limit, Parse, Rate (+9 more)

### Community 14 - "Community 14"
Cohesion: 0.14
Nodes (6): BACKENDS, MAX_TIMEOUT_MS, RawBackend, RawConfig, RawHealth, RawTcp

### Community 16 - "Community 16"
Cohesion: 0.23
Nodes (5): Gauge, Gauge<'a>, Metrics, renders_counter_types_and_releases_live_gauges(), Snapshot

### Community 17 - "Community 17"
Cohesion: 0.15
Nodes (12): ConfigError, Backends, ConnectionLimit, Encoding, MinimumInterval, Parse, ProbeInterval, Read (+4 more)

### Community 18 - "Community 18"
Cohesion: 0.27
Nodes (6): Config, SelfProxy, defaults_are_usable(), parses_phase_three_options_and_rejects_bad_health_settings(), TcpConfig, validates_shipped_example()

### Community 19 - "Community 19"
Cohesion: 0.33
Nodes (11): lb-admin, lb-balancing, lb-config, lb-core, lb-health, lb-metrics, lb-proxy, lb-routing (+3 more)

### Community 21 - "Community 21"
Cohesion: 0.42
Nodes (4): full(), ProxyBody, message(), request_authority()

### Community 22 - "Community 22"
Cohesion: 0.36
Nodes (3): sanitize(), tokens(), websocket()

### Community 23 - "Community 23"
Cohesion: 0.28
Nodes (3): Proxy, serve_connection(), serve_http()

### Community 24 - "Community 24"
Cohesion: 0.36
Nodes (7): data(), notice, number, refresh(), reload, renderRoutes(), routeTable

### Community 25 - "Community 25"
Cohesion: 0.29
Nodes (7): RawAlgorithm, ConsistentHash, IpHash, LeastConnections, RoundRobin, SmoothWeightedRoundRobin, WeightedLeastConnections

## Knowledge Gaps
- **66 isolated node(s):** `ConsistentHash`, `IpHash`, `LeastConnections`, `RoundRobin`, `SmoothWeightedRoundRobin` (+61 more)
  These have ≤1 connection - possible missing edges. (Counts symbols only; 175 node(s) total have ≤1 connection when file, concept and rationale nodes are included.)
- **2 thin communities (<3 nodes) omitted from report** — run `graphify query` to explore isolated nodes.

## Suggested Questions
_Questions this graph is uniquely positioned to answer:_

- **Why does `timeout()` connect `Community 1` to `Community 4`, `Community 8`, `Community 9`, `Community 11`, `Community 12`, `Community 13`, `Community 14`, `Community 15`, `Community 17`, `Community 18`, `Community 20`, `Community 23`?**
  _High betweenness centrality (0.167) - this node is a cross-community bridge._
- **Are the 26 inferred relationships involving `timeout()` (e.g. with `serve()` and `.serve()`) actually correct?**
  _`timeout()` has 26 INFERRED edges - model-reasoned connections that need verification._
- **What connects `ConsistentHash`, `IpHash`, `LeastConnections` to the rest of the system?**
  _66 weakly-connected nodes found - possible missing edges._
- **Should `Community 0` be split into smaller, more focused modules?**
  _Cohesion score 0.06939890710382514 - nodes in this community are weakly interconnected._
- **Why does `HttpConfig` connect `Community 12` to `Community 1`, `Community 2`, `Community 3`, `Community 5`, `Community 6`, `Community 11`, `Community 13`, `Community 14`, `Community 15`, `Community 23`?**
  _High betweenness centrality (0.113) - this node is a cross-community bridge._
- **Should `Community 1` be split into smaller, more focused modules?**
  _Cohesion score 0.1187980433263452 - nodes in this community are weakly interconnected._
- **Why does `ConfigError` connect `Community 17` to `Community 0`, `Community 1`, `Community 11`, `Community 13`, `Community 14`, `Community 18`?**
  _High betweenness centrality (0.042) - this node is a cross-community bridge._