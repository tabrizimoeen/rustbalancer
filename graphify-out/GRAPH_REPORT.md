# Graph Report - RustBalancer  (2026-12-05)

## Corpus Check
- cluster-only mode — file stats not available

## Summary
- 169 nodes · 338 edges · 8 communities
- Extraction: 95% EXTRACTED · 5% INFERRED · 0% AMBIGUOUS · INFERRED: 16 edges (avg confidence: 0.85)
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
1. `ConfigError` - 15 edges
2. `timeout()` - 13 edges
3. `ConnectionStats` - 12 edges
4. `Backend` - 11 edges
5. `RegistryError` - 10 edges
6. `Balancer` - 10 edges
7. `BackendRegistry` - 10 edges
8. `Config` - 10 edges
9. `accept()` - 10 edges
10. `TcpConfig` - 9 edges

## Surprising Connections (you probably didn't know these)
- `Proxy` --references--> `ConnectionStats`  [EXTRACTED]
  tests/tcp.rs → crates/lb-transport/src/lib.rs
- `join()` --references--> `ServerError`  [EXTRACTED]
  tests/tcp.rs → crates/lb-transport/src/lib.rs
- `Proxy` --references--> `ServerError`  [EXTRACTED]
  tests/tcp.rs → crates/lb-transport/src/lib.rs
- `accept()` --calls--> `timeout()`  [INFERRED]
  tests/tcp.rs → crates/lb-config/src/lib.rs
- `applies_backpressure_until_capacity_becomes_available()` --calls--> `timeout()`  [INFERRED]
  tests/tcp.rs → crates/lb-config/src/lib.rs

## Import Cycles
- None detected.

## Communities (8 total, 0 thin omitted)

### Community 0 - "Community 0"
Cohesion: 0.09
Nodes (12): TcpConfig, Admission, ConnectionStats, forward(), report_join(), ServerError, Accept, Bind (+4 more)

### Community 1 - "Community 1"
Cohesion: 0.21
Nodes (14): timeout(), accept(), applies_backpressure_until_capacity_becomes_available(), backend(), drain_deadline_cancels_stuck_sessions_and_releases_accounting(), join(), Proxy, read_to_end() (+6 more)

### Community 2 - "Community 2"
Cohesion: 0.10
Nodes (13): AppError, Config, ListenerAddress, Logging, Server, Signal, Cli, Command (+5 more)

### Community 3 - "Community 3"
Cohesion: 0.14
Nodes (11): accounting_is_released_on_drop(), Backend, BackendSpec, ConnectionGuard, MAX_BACKENDS, RegistryError, Address, Count (+3 more)

### Community 4 - "Community 4"
Cohesion: 0.13
Nodes (9): BACKENDS, MAX_CONFIG_BYTES, MAX_CONNECTIONS, MAX_TIMEOUT_MS, RawAlgorithm, RoundRobin, RawBackend, RawConfig (+1 more)

### Community 5 - "Community 5"
Cohesion: 0.21
Nodes (8): advances_once_per_connection_and_wraps_candidate_order(), Balancer, balancer(), balances_concurrent_selections(), Selection, Algorithm, RoundRobin, BackendRegistry

### Community 6 - "Community 6"
Cohesion: 0.17
Nodes (12): Config, ConfigError, Backends, ConnectionLimit, Encoding, Parse, Read, SelfProxy (+4 more)

### Community 7 - "Community 7"
Cohesion: 0.60
Nodes (5): lb-balancing, lb-config, lb-core, lb-transport, load-balancer

## Knowledge Gaps
- **19 isolated node(s):** `Accept`, `Bind`, `Forward`, `NoUpstream`, `Config` (+14 more)
  These have ≤1 connection - possible missing edges. (Counts symbols only; 60 node(s) total have ≤1 connection when file, concept and rationale nodes are included.)

## Suggested Questions
_Questions this graph is uniquely positioned to answer:_

- **Why does `Config` connect `Community 6` to `Community 0`, `Community 1`, `Community 2`, `Community 4`, `Community 5`?**
  _High betweenness centrality (0.184) - this node is a cross-community bridge._
- **Are the 9 inferred relationships involving `timeout()` (e.g. with `forward()` and `.serve()`) actually correct?**
  _`timeout()` has 9 INFERRED edges - model-reasoned connections that need verification._
- **What connects `Accept`, `Bind`, `Forward` to the rest of the system?**
  _19 weakly-connected nodes found - possible missing edges._
- **Should `Community 0` be split into smaller, more focused modules?**
  _Cohesion score 0.09090909090909091 - nodes in this community are weakly interconnected._
- **Why does `timeout()` connect `Community 1` to `Community 0`, `Community 4`, `Community 6`?**
  _High betweenness centrality (0.106) - this node is a cross-community bridge._
- **Should `Community 2` be split into smaller, more focused modules?**
  _Cohesion score 0.1 - nodes in this community are weakly interconnected._
- **Why does `ConfigError` connect `Community 6` to `Community 1`, `Community 3`, `Community 4`?**
  _High betweenness centrality (0.100) - this node is a cross-community bridge._