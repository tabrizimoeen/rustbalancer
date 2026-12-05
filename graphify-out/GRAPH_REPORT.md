# Graph Report - RustBalancer  (2026-12-05)

## Corpus Check
- cluster-only mode — file stats not available

## Summary
- 245 nodes · 512 edges · 8 communities
- Extraction: 96% EXTRACTED · 4% INFERRED · 0% AMBIGUOUS · INFERRED: 23 edges (avg confidence: 0.85)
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

## God Nodes (most connected - your core abstractions)
1. `ConfigError` - 19 edges
2. `BackendHealth` - 16 edges
3. `timeout()` - 16 edges
4. `Balancer` - 15 edges
5. `Algorithm` - 13 edges
6. `Backend` - 13 edges
7. `ConnectionStats` - 12 edges
8. `accept()` - 12 edges
9. `RegistryError` - 11 edges
10. `read_to_end()` - 11 edges

## Surprising Connections (you probably didn't know these)
- `Proxy` --references--> `ConnectionStats`  [EXTRACTED]
  tests/tcp.rs → crates/lb-transport/src/lib.rs
- `join()` --references--> `ServerError`  [EXTRACTED]
  tests/tcp.rs → crates/lb-transport/src/lib.rs
- `Proxy` --references--> `ServerError`  [EXTRACTED]
  tests/tcp.rs → crates/lb-transport/src/lib.rs
- `accept()` --calls--> `timeout()`  [INFERRED]
  tests/tcp.rs → crates/lb-config/src/lib.rs
- `accept_payload()` --calls--> `timeout()`  [INFERRED]
  tests/tcp.rs → crates/lb-config/src/lib.rs

## Import Cycles
- None detected.

## Communities (8 total, 0 thin omitted)

### Community 0 - "Community 0"
Cohesion: 0.06
Nodes (33): BACKENDS, Config, ConfigError, Backends, ConnectionLimit, Encoding, MinimumInterval, Parse (+25 more)

### Community 1 - "Community 1"
Cohesion: 0.08
Nodes (11): Admission, ConnectionStats, forward(), report_join(), ServerError, Accept, Bind, SessionError (+3 more)

### Community 2 - "Community 2"
Cohesion: 0.13
Nodes (23): advances_once_per_connection_and_wraps_candidate_order(), Balancer, balancer(), balances_concurrent_selections(), CandidateOrder, Ranked, Rotated, CLIENT (+15 more)

### Community 3 - "Community 3"
Cohesion: 0.21
Nodes (17): timeout(), accept(), accept_payload(), active_probe_skips_and_then_restores_a_backend(), applies_backpressure_until_capacity_becomes_available(), backend(), drain_deadline_cancels_stuck_sessions_and_releases_accounting(), join() (+9 more)

### Community 4 - "Community 4"
Cohesion: 0.14
Nodes (16): allows_one_half_open_attempt_across_observation_sources(), Attempt, BackendHealth, cancelled_and_failed_trials_reopen_the_circuit(), Circuit, Closed, HalfOpen, Open (+8 more)

### Community 5 - "Community 5"
Cohesion: 0.12
Nodes (13): accounting_is_released_on_drop(), Backend, BackendSpec, ConnectionGuard, MAX_BACKENDS, MAX_WEIGHT, RegistryError, Address (+5 more)

### Community 6 - "Community 6"
Cohesion: 0.10
Nodes (13): AppError, Config, ListenerAddress, Logging, Server, Signal, Cli, Command (+5 more)

### Community 7 - "Community 7"
Cohesion: 0.47
Nodes (6): lb-balancing, lb-config, lb-core, lb-health, lb-transport, load-balancer

## Knowledge Gaps
- **37 isolated node(s):** `Backends`, `ConnectionLimit`, `Encoding`, `MinimumInterval`, `Parse` (+32 more)
  These have ≤1 connection - possible missing edges. (Counts symbols only; 87 node(s) total have ≤1 connection when file, concept and rationale nodes are included.)

## Suggested Questions
_Questions this graph is uniquely positioned to answer:_

- **Why does `Config` connect `Community 0` to `Community 1`, `Community 2`, `Community 3`, `Community 6`?**
  _High betweenness centrality (0.127) - this node is a cross-community bridge._
- **Are the 11 inferred relationships involving `timeout()` (e.g. with `forward()` and `.serve()`) actually correct?**
  _`timeout()` has 11 INFERRED edges - model-reasoned connections that need verification._
- **What connects `Backends`, `ConnectionLimit`, `Encoding` to the rest of the system?**
  _37 weakly-connected nodes found - possible missing edges._
- **Should `Community 0` be split into smaller, more focused modules?**
  _Cohesion score 0.055152394775036286 - nodes in this community are weakly interconnected._
- **Why does `timeout()` connect `Community 3` to `Community 0`, `Community 1`?**
  _High betweenness centrality (0.093) - this node is a cross-community bridge._
- **Should `Community 1` be split into smaller, more focused modules?**
  _Cohesion score 0.08403361344537816 - nodes in this community are weakly interconnected._
- **Why does `ConfigError` connect `Community 0` to `Community 3`, `Community 5`?**
  _High betweenness centrality (0.093) - this node is a cross-community bridge._