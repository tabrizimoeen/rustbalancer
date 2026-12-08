# Graph Report - rustbalancer  (2026-12-08)

## Corpus Check
- cluster-only mode — file stats not available

## Summary
- 899 nodes · 1924 edges · 42 communities (38 shown, 4 thin omitted)
- Extraction: 97% EXTRACTED · 3% INFERRED · 0% AMBIGUOUS · INFERRED: 59 edges (avg confidence: 0.83)
- Token cost: 0 input · 0 output

## Graph Freshness
- Built from commit: `596802a2`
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

## God Nodes (most connected - your core abstractions)
1. `HttpConfig` - 25 edges
2. `timeout()` - 25 edges
3. `ConfigError` - 22 edges
4. `HttpConfigError` - 19 edges
5. `Metrics` - 19 edges
6. `BackendHealth` - 16 edges
7. `Proxy` - 15 edges
8. `Balancer` - 15 edges
9. `HttpServerError` - 14 edges
10. `AdminAuth` - 14 edges

## Surprising Connections (you probably didn't know these)
- `Proxy` --references--> `HttpServerError`  [INFERRED]
  tests/http.rs → crates/lb-proxy/src/lib.rs
- `http2_transfer_observes_completion_after_grpc_trailers()` --references--> `Frames`  [INFERRED]
  crates/lb-proxy/src/telemetry_tests.rs → tests/http.rs
- `Proxy` --references--> `ConnectionStats`  [EXTRACTED]
  tests/tcp.rs → crates/lb-transport/src/lib.rs
- `Proxy` --references--> `ServerError`  [EXTRACTED]
  tests/tcp.rs → crates/lb-transport/src/lib.rs
- `join()` --references--> `ServerError`  [EXTRACTED]
  tests/tcp.rs → crates/lb-transport/src/lib.rs

## Import Cycles
- 2-file cycle: `crates/lb-config/src/http.rs -> crates/lb-config/src/lib.rs -> crates/lb-config/src/http.rs`
- 2-file cycle: `crates/lb-metrics/src/lib.rs -> crates/lb-metrics/src/transfer.rs -> crates/lb-metrics/src/lib.rs`

## Communities (42 total, 4 thin omitted)

### Community 0 - "Community 0"
Cohesion: 0.05
Nodes (15): bounded(), BoxError, full(), ProxyBody, TimedBody, ObservedConnector, sanitize(), tokens() (+7 more)

### Community 1 - "Community 1"
Cohesion: 0.07
Nodes (35): advances_once_per_connection_and_wraps_candidate_order(), Balancer, balancer(), balances_concurrent_selections(), CandidateOrder, Ranked, Rotated, CLIENT (+27 more)

### Community 2 - "Community 2"
Cohesion: 0.06
Nodes (36): AdminConfig, HttpConfig, HttpConfigError, AdminAddress, AdminNonLoopback, AdminPlaintext, Common, Limit (+28 more)

### Community 3 - "Community 3"
Cohesion: 0.08
Nodes (28): App, asset(), authenticate(), BackendEntry, BackendSlot, dashboard(), dispatch(), harden() (+20 more)

### Community 4 - "Community 4"
Cohesion: 0.08
Nodes (17): Gauge, Gauge<'a>, Metrics, renders_counter_types_and_releases_live_gauges(), Snapshot, BOUNDS, cancellation_and_timeout_have_distinct_terminal_outcomes(), Dial (+9 more)

### Community 5 - "Community 5"
Cohesion: 0.11
Nodes (23): closes_an_idle_connection_before_http_protocol_detection(), Frames, full(), global_rate_limit_rejects_excess_without_touching_upstream(), host_and_path_routes_strip_hop_headers_and_reuse_http1_upstream(), http2_forwards_grpc_frames_and_status_trailers(), idle_tls_handshake_expires_and_releases_its_slot(), listener() (+15 more)

### Community 6 - "Community 6"
Cohesion: 0.08
Nodes (16): routing(), scenario(), MAX_PER_ROUTE, MAX_UNIQUE_UPSTREAMS, Route, RouteError, Count, Duplicate (+8 more)

### Community 7 - "Community 7"
Cohesion: 0.07
Nodes (18): AppError, Config, HttpConfig, HttpServer, ListenerAddress, Logging, ReloadPath, Server (+10 more)

### Community 8 - "Community 8"
Cohesion: 0.12
Nodes (13): timeout(), accept(), serve(), cancel_before_headers_and_header_timeout_are_not_successes(), cancellation_deadline_and_admission_release_live_gauges(), completed_and_truncated_streams_are_distinct(), headers(), http2_transfer_observes_completion_after_grpc_trailers() (+5 more)

### Community 9 - "Community 9"
Cohesion: 0.13
Nodes (16): allows_one_half_open_attempt_across_observation_sources(), Attempt, BackendHealth, cancelled_and_failed_trials_reopen_the_circuit(), Circuit, Closed, HalfOpen, Open (+8 more)

### Community 10 - "Community 10"
Cohesion: 0.07
Nodes (30): env, name, runs-on, steps, timeout-minutes, COMPOSE_PROJECT_NAME, RUSTBALANCER_PORT, jobs (+22 more)

### Community 11 - "Community 11"
Cohesion: 0.12
Nodes (9): close(), evaluate(), phase(), worker(), resources(), response(), Window, Measurements (+1 more)

### Community 12 - "Community 12"
Cohesion: 0.24
Nodes (16): accept(), accept_payload(), active_probe_skips_and_then_restores_a_backend(), applies_backpressure_until_capacity_becomes_available(), backend(), drain_deadline_cancels_stuck_sessions_and_releases_accounting(), join(), passive_circuit_skips_a_backend_after_the_threshold() (+8 more)

### Community 13 - "Community 13"
Cohesion: 0.13
Nodes (17): bearer(), BIN, cli_validates_tokens_and_legacy_health_requires_authentication(), code(), CONFIG, dashboard_is_isolated_and_reload_retains_the_last_valid_routes(), ENV, exchange() (+9 more)

### Community 14 - "Community 14"
Cohesion: 0.18
Nodes (11): main(), run(), network_state(), running(), version(), wait_ready(), interrupted(), main() (+3 more)

### Community 15 - "Community 15"
Cohesion: 0.13
Nodes (7): Admission, ConnectionStats, forward(), report_join(), SessionError, Forward, NoUpstream

### Community 17 - "Community 17"
Cohesion: 0.14
Nodes (8): BACKENDS, MAX_CONFIG_BYTES, MAX_CONNECTIONS, MAX_TIMEOUT_MS, RawBackend, RawConfig, RawHealth, RawTcp

### Community 18 - "Community 18"
Cohesion: 0.24
Nodes (7): available_ports(), configurations(), load_worker(), main(), read_response(), run_benchmark(), run_load()

### Community 19 - "Community 19"
Cohesion: 0.15
Nodes (12): ConfigError, Backends, ConnectionLimit, Encoding, MinimumInterval, Parse, ProbeInterval, Read (+4 more)

### Community 20 - "Community 20"
Cohesion: 0.15
Nodes (3): ADMIN_HEALTH_PATH, MAX_PEM_BYTES, NANOS_PER_TOKEN

### Community 21 - "Community 21"
Cohesion: 0.22
Nodes (5): Security, Tls, admits_burst_and_refills_without_clock_rewind(), Bucket, RateLimiter

### Community 22 - "Community 22"
Cohesion: 0.19
Nodes (3): main(), binary(), FailureReports

### Community 23 - "Community 23"
Cohesion: 0.29
Nodes (7): Config, SelfProxy, defaults_are_usable(), parses_phase_three_options_and_rejects_bad_health_settings(), TcpConfig, validates_shipped_example(), BackendRegistry

### Community 24 - "Community 24"
Cohesion: 0.27
Nodes (8): load_tls(), read_pem(), SecurityError, AdminToken, MissingKey, PemTooLarge, ReadPem, Tls

### Community 25 - "Community 25"
Cohesion: 0.22
Nodes (4): ServerError, Accept, Bind, TcpServer

### Community 26 - "Community 26"
Cohesion: 0.33
Nodes (11): lb-admin, lb-balancing, lb-config, lb-core, lb-health, lb-metrics, lb-proxy, lb-routing (+3 more)

### Community 27 - "Community 27"
Cohesion: 0.20
Nodes (9): services, x-backend, cap_drop, image, network_mode, read_only, security_opt, user (+1 more)

### Community 28 - "Community 28"
Cohesion: 0.33
Nodes (3): AdminAuth, requires_exact_bearer_token_and_rejects_duplicate_headers(), valid_token()

### Community 29 - "Community 29"
Cohesion: 0.33
Nodes (6): bars(), main(), num(), read(), render(), table()

### Community 30 - "Community 30"
Cohesion: 0.22
Nodes (9): cap_drop, command, image, network_mode, read_only, security_opt, user, volumes (+1 more)

### Community 31 - "Community 31"
Cohesion: 0.22
Nodes (9): cap_drop, command, image, network_mode, read_only, security_opt, user, volumes (+1 more)

### Community 32 - "Community 32"
Cohesion: 0.22
Nodes (9): cap_drop, command, image, network_mode, read_only, security_opt, user, volumes (+1 more)

### Community 33 - "Community 33"
Cohesion: 0.25
Nodes (8): build, cap_drop, init, ports, read_only, security_opt, stop_grace_period, proxy

### Community 34 - "Community 34"
Cohesion: 0.36
Nodes (7): data(), notice, number, refresh(), reload, renderRoutes(), routeTable

### Community 35 - "Community 35"
Cohesion: 0.29
Nodes (7): RawAlgorithm, ConsistentHash, IpHash, LeastConnections, RoundRobin, SmoothWeightedRoundRobin, WeightedLeastConnections

### Community 36 - "Community 36"
Cohesion: 0.53
Nodes (3): main(), handler(), serve_connection()

### Community 37 - "Community 37"
Cohesion: 0.33
Nodes (6): interval, retries, start_period, test, timeout, healthcheck

### Community 38 - "Community 38"
Cohesion: 0.40
Nodes (5): environment, environment, environment, PYTHONDONTWRITEBYTECODE, environment

## Knowledge Gaps
- **67 isolated node(s):** `ConsistentHash`, `IpHash`, `LeastConnections`, `RoundRobin`, `SmoothWeightedRoundRobin` (+62 more)
  These have ≤1 connection - possible missing edges. (Counts symbols only; 285 node(s) total have ≤1 connection when file, concept and rationale nodes are included.)
- **4 thin communities (<3 nodes) omitted from report** — run `graphify query` to explore isolated nodes.

## Suggested Questions
_Questions this graph is uniquely positioned to answer:_

- **Why does `HttpConfig` connect `Community 2` to `Community 0`, `Community 3`, `Community 5`, `Community 6`, `Community 7`, `Community 17`, `Community 21`, `Community 24`?**
  _High betweenness centrality (0.093) - this node is a cross-community bridge._
- **Are the 13 inferred relationships involving `timeout()` (e.g. with `.parse()` and `serve()`) actually correct?**
  _`timeout()` has 13 INFERRED edges - model-reasoned connections that need verification._
- **What connects `ConsistentHash`, `IpHash`, `LeastConnections` to the rest of the system?**
  _67 weakly-connected nodes found - possible missing edges._
- **Should `Community 0` be split into smaller, more focused modules?**
  _Cohesion score 0.05194805194805195 - nodes in this community are weakly interconnected._
- **Why does `timeout()` connect `Community 8` to `Community 0`, `Community 2`, `Community 5`, `Community 9`, `Community 12`, `Community 15`, `Community 17`, `Community 19`, `Community 23`, `Community 25`?**
  _High betweenness centrality (0.076) - this node is a cross-community bridge._
- **Should `Community 1` be split into smaller, more focused modules?**
  _Cohesion score 0.06612021857923497 - nodes in this community are weakly interconnected._
- **Why does `Protocol` connect `Community 3` to `Community 0`, `Community 2`, `Community 6`?**
  _High betweenness centrality (0.036) - this node is a cross-community bridge._