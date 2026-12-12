# RustBalancer project status

## Completed

- Phase 1 · Inspected and installed the current stable Rust toolchain in the build environment. Created the Edition 2024 Cargo workspace, engineering instructions, architecture documentation, typed domain and validated TOML, backend registry and per-backend accounting, Clap CLI, and JSON tracing.
- Phase 2 · Implemented one Tokio TCP listener, ordered concurrent Round Robin, bounded admission, streaming TCP forwarding with half-close preservation, upstream dial failover, per-attempt dial and whole-session deadlines, listener and backend accounting, and bounded graceful draining. Added six loopback integration tests.

- Phase 3 · Added five balancing strategies alongside Round Robin, validated per-backend weights, optional active TCP probes and passive dial checks, and per-backend circuit breakers with a single recovery trial.

- Phase 4 · Added a Hyper reverse proxy with HTTP/1.1 and HTTP/2 prior knowledge, host and path routing, upstream connection pooling, streaming uploads and downloads, HTTP/1.1 WebSocket tunnels, and HTTP/2 gRPC frame and trailer forwarding.

- Phase 5 · Added Rustls HTTPS termination with ALPN, handshake admission and timeout, a global HTTP token bucket, and an opt-in bearer-protected administration health endpoint.

- Phase 6 · Added an isolated local Axum management listener, authenticated Persian dashboard and management API, Prometheus-format HTTP metrics, and atomic HTTP route reload with ArcSwap.

- Phase 7 · Added the multi-stage Docker image and local Compose demo, a native Linux deployment guide, Criterion routing benchmarks, and a reproducible HTTP stress and comparative load harness.

## Architecture decisions

- The first backend slot is assigned in accept order. Failover tries each remaining backend at most once, before forwarding traffic.
- The connection cap bounds in-process session tasks. Additional TCP handshakes can queue in the OS backlog until admission becomes available.
- The lifetime deadline is measured from accept, including time spent dialing. The shutdown deadline runs independently after closing the listener.
- Configuration uses numeric endpoints and is fully parsed and validated at startup. Future-phase directories enter the Cargo workspace when their implementations land.

## Verification

Linux x86_64, Rust and Cargo 1.100.1.

| Quality gate | Phase 1 | Phase 2 | Phase 3 | Phase 4 | Phase 5 | Phase 6 | Phase 7 |
| --- | --- | --- | --- | --- | --- | --- | --- |
| `cargo fmt --all` | Passed | Passed | Passed | Passed | Passed | Passed | Passed |
| `cargo fmt --all -- --check` | Passed | Passed | Passed | Passed | Passed | Passed | Passed |
| `cargo check --workspace --all-targets` | Passed | Passed | Passed | Passed | Passed | Passed | Passed |
| `cargo clippy --workspace --all-targets --all-features -- -D warnings` | Passed | Passed | Passed | Passed | Passed | Passed | Passed |
| `cargo test --workspace --all-features` | 7 passed | 13 passed, including 6 TCP integration tests | 22 passed, including 8 TCP integration tests | 32 passed, including 8 TCP and 8 HTTP integration tests | 39 passed, including 8 TCP, 11 HTTP and 1 management integration test | 44 passed, including 8 TCP, 12 HTTP and 2 management integration tests | 44 passed |
| `cargo build --workspace --release` | Passed | Passed | Passed | Passed | Passed | Passed | Passed |

The TCP integration suite verifies three-backend rotation and 128 KiB transfers, both directions of half-close, dial failover, admission backpressure, the session deadline, successful drain, forced cancellation, and counter release.

A Linux smoke test launched the release binary with the shipped configuration on port 8080. Four connections reached backends on ports 8081, 8082, 8083, then 8082 after taking port 8081 offline. Final counters showed four accepted sessions and one failed dial. SIGTERM exited with code 0.

`cargo check --locked --workspace --all-targets --target x86_64-pc-windows-msvc` passed from Linux. Native Windows execution remains unverified.

Phase 3 passed all six workspace gates and the Windows MSVC cross-check. The eight TCP integration tests passed five additional consecutive runs. The new tests cover backend ejection after dial failures, active recovery, and single-trial admission. A release smoke test sent 80 TCP connections through smooth weighted Round Robin and observed 50, 20, and 10 connections for configured weights 5, 2, and 1.

Phase 4 passed all six workspace gates and the Windows MSVC cross-check. The HTTP integration tests cover routing precedence, repeat-header filtering, upstream connection reuse, gRPC status trailers, both directions of a WebSocket tunnel, streaming uploads and downloads, overload, stream deadlines, first-request deadlines, and POST failure without retry. A release smoke test ran the sample configuration with two real loopback HTTP backends. Both routes returned the expected backend, including query preservation and the segment boundary case.

Phase 5 passed all six Linux workspace gates. The TLS integration client verified the test certificate and negotiated HTTP/1.1 and HTTP/2 over TLS. The release smoke test forwarded a request over trusted HTTPS and verified management responses of 401 without credentials and 200 with the configured token. The Windows MSVC cross-check was attempted and stopped while building ring because the Linux runner lacks the MSVC librarian `lib.exe`. Native Windows remains unverified for this phase.

Phase 6 passed all six Linux workspace gates and `node --check dashboard/dashboard.js`. A release smoke test verified the dashboard's authentication challenge and asset delivery on the local management listener, HTTP forwarding on the data listener, Prometheus exposition, switching to a second live backend through reload, and preservation of the first backend after an invalid configuration. The Windows MSVC check remains blocked in the Linux runner by the missing MSVC librarian `lib.exe`.

Phase 6 HTTP pool follow-up passed all six Linux gates. A keep-alive integration test and a release smoke test each verified HTTP Round Robin across three real backends. The release management API listed all three sample endpoints, and the reload integration test verified that additional upstreams become visible after a route reload.

Phase 7 passed all six Linux gates. Criterion quick-mode route lookup and upstream selection centered at 22.7 ns for 1 route, 43.7 ns for 32 routes and 275.5 ns for 256 routes. The RustBalancer-only stress run verified 100,000 HTTP responses at 128 concurrent clients, distributed 33,334, 33,333 and 33,333 requests across the three backends. Its p99 client round-trip latency was 9.295 ms in this run.

The comparison ran three repetitions per target, each with 30,000 measured requests, 32 concurrent clients, 1,000 warm-up requests and 1 KiB response bodies on the same Linux host. All 360,000 measured responses passed validation. Median of the three runs:

| Target | Requests/s | p95 ms | p99 ms |
| --- | ---: | ---: | ---: |
| Direct backend | 56,722 | 1.011 | 1.134 |
| RustBalancer 0.1.0 | 61,372 | 0.971 | 1.095 |
| HAProxy 3.0.11 | 59,193 | 0.772 | 1.375 |
| NGINX 1.26.3 | 49,977 | 0.828 | 1.429 |

The earlier raw comparison and stress artifacts were removed during the
2026-12-07 cleanup at the user's request. See the [workload](benches/README.md).
Client and fixture overhead and shared-host scheduling affect the measurements.
They are specific to this test and do not establish saturation or a production
performance ranking.

Docker Compose v2.39.4 validated the model. A Linux native build using the Docker build-stage file set succeeded, and a native smoke test exercised the exact Compose proxy configuration and all three labeled fixtures. The actual container build and startup could not run because the sandbox could not connect to the Docker daemon socket.

## Local verification follow-up (2026-12-06)

The user's development build runs inside Ubuntu on WSL 2. The existing release
artifact was confirmed to be a Linux x86_64 ELF executable. Native Windows MSVC
verification is a separate target and is not a prerequisite for this WSL workflow.

- Added `.github/workflows/verify.yml` with Linux and Windows Rust quality gates,
  a release HTTP smoke test, and a Docker Compose build/start/backend-response
  check. The workflow YAML and embedded Python syntax were validated locally;
  GitHub-hosted execution has not been performed in this session.
- Documented WSL verification commands and the distinction between Linux and
  native Windows builds in `docs/deployment.md`.
- Ubuntu initially failed to start with `Wsl/Service/CreateInstance/E_FAIL`
  (error code 6, failure step 2). After an authorized `wsl --shutdown`, Ubuntu
  started successfully with Rust/Cargo 1.100.1. WSL formatting, the locked
  workspace/all-targets check, and strict all-features Clippy passed. All 44 WSL
  tests passed, including 12 HTTP, 8 TCP, and 2 management integration tests.
  The locked workspace release build also passed. A release HTTP smoke test
  validated 1,000 responses with 16 clients, 100 warm-up requests, and 1 KiB
  bodies; the three backends received 334, 333, and 333 measured requests. This
  short functional check does not establish production capacity or performance.
- Native Windows formatting and the dashboard JavaScript syntax check passed.
  Native Windows check, strict Clippy, tests, and release build all stopped during
  dependency compilation because `link.exe` is missing. Visual Studio Installer
  reported no installed Visual Studio instances. No native Windows tests ran.
- Initial Cargo downloads failed with TLS/timeouts. A retry with process-local
  `CARGO_HTTP_MULTIPLEXING=false` succeeded; no permanent Cargo setting was changed.
- Docker Compose configuration validation passed. Docker Desktop's Linux engine
  did not respond within a bounded 15-second version check, including after the
  WSL restart. Container build/startup remains unverified on this machine.

Local command logs are under `target/verification/` (ignored by Git).

## Performance suite follow-up (2026-12-06)

- Added independent duration-based HTTP Load, stepped Stress with Recovery, and
  Soak tools, plus fresh-connection benchmarks for all six TCP algorithms.
- Added a one-command Python runner and Windows/WSL PowerShell wrapper with dated
  result directories, readable summaries, configurable repetitions/weights and
  a separate short smoke mode. See [the guide](docs/performance-testing.md) and
  [ADR 0008](docs/adr/0008-endurance-and-algorithm-benchmarks.md).
- On Ubuntu WSL with Rust 1.100.1, formatting, locked workspace/all-targets check,
  strict all-features Clippy, all 44 Rust tests and the locked workspace release
  build passed. Logs: `target/verification/performance-*.log`.
- Seven Python harness tests passed, including corrupted responses, overload,
  process death, interval-level acceptance and bounded latency accounting.
  Short end-to-end HTTP and six-algorithm smoke runs passed. PowerShell syntax
  parsing and Python compilation checks passed.
- The requested full run is in progress: Load and stepped Stress have completed,
  Recovery returned to zero errors, and a continuous 1,800-second Soak is running.
  Its current JSON/JSONL files are `benches/results/2026-12-06-endurance.*`.
  Full algorithm measurements will run after Soak to avoid competing workloads.
- No Rust source or Cargo manifests changed in this follow-up, so the committed
  Graphify graph does not require regeneration.

## TCP benchmark readiness investigation (2026-12-06)

- Reproduced the user's TCP readiness failure after the first three algorithm
  runs. Linux conntrack occupancy reached 262,143 of 262,144 entries; kernel
  messages confirmed `nf_conntrack: table full, dropping packet`. A subsequent
  run timed out preparing the Python fixture itself, before launching a proxy.
  Failed reports remain under `benches/results/20261206-152737-344971Z/`,
  `20261206-153239-576841Z/` and `20261206-153419-135236Z/`.
- Added optional WSL `-IsolatedNetwork` execution using a temporary network
  namespace and privilege drop to the regular user. Host network settings and
  conntrack limits are unchanged. Added Linux network diagnostics to reports,
  last-probe errors to readiness failures, and persistent TCP child logs.
- Nine Python harness tests passed, including readiness timeout diagnostics and
  child-log retention. PowerShell parsing and Bash syntax checks passed. The
  namespace bootstrap was confirmed to execute its command as UID 1000.
- Full isolated TCP benchmark passed under
  `benches/results/20261206-153539-176071Z/`: six algorithms, three repeats,
  20-second measurements and 3-second warmups with 32 clients/source IPs.
  All 18 runs completed, validating 1,896,905 measured responses with zero
  completed errors; 468 requests unfinished at measurement deadlines were
  separately censored. Conntrack occupancy in that namespace stayed at zero
  when inspected. These remain local loopback measurements.
- The actual PowerShell isolation path passed formatting, locked workspace
  check, strict all-features Clippy, all 44 Rust tests and the workspace release
  build. Logs are under `benches/results/20261206-154738-004632Z/`.
- Additional Python runs exposed a separate timing-sensitive corruption test:
  its 150ms measurement could expire before observing the injected response,
  including in an isolated namespace. Increased only that test's duration to
  2 seconds; its corruption/error assertions and workload acceptance criteria
  are unchanged. All nine Python tests passed after this change in the isolated
  namespace.
- The actual PowerShell `-Suite all -Smoke -Verify -IsolatedNetwork` invocation
  completed with exit code zero; both HTTP and TCP smoke workloads passed.
- This follow-up reruns HTTP endurance only in smoke mode. The older standalone
  `2026-12-06-endurance.json` remains incomplete (no completed Soak result), so
  it does not establish a completed long-duration HTTP suite.
- No Rust source or Cargo manifests changed; Graphify regeneration is not needed.

## HTML performance report (2026-12-06)

- Created the offline Persian report at
  `benches/results/20261206-153539-176071Z/REPORT.html`, using the completed
  18-run TCP benchmark and the separately labeled HTTP smoke/quality-gate run
  `20261206-154738-004632Z`. It explicitly leaves long Soak unverified.
- Added `tools/performance_html.py` to regenerate the standalone report, with
  throughput/p95/p99 selection, backend-share charts, HTTP error-rate charts,
  detailed tables, embedded JSON download and browser printing.
- Verified embedded totals against JSON (1,896,905 successful measured TCP
  responses), all four SVG charts, no external asset dependencies, and the
  smoke-only label. Rendered and visually inspected the report in headless
  Chrome; its throughput-to-p99 selector check passed in the browser.
- No Rust code or manifests changed in this reporting-only follow-up.

## Completed user performance run (2026-12-06)

- User run `benches/results/20261206-183519-883781Z/` completed with overall
  PASS: all Rust gates, HTTP Load/Stress/Recovery, 180-second Soak and all
  18 TCP benchmark measurements. HTTP recovery and Soak had zero errors;
  Soak first/last RSS was 17,540/17,540 KiB, and FD counts were 44/39.
- Windows System events showed Modern Standby from 22:13:06 to 22:42:10
  Tehran time during this run. Wall-clock duration includes that interruption;
  repeat uninterrupted before treating benchmark differences as significant.
- Created and visually inspected `REPORT.html` in that run directory. Updated
  the generator to show the actual Soak duration and distinguish same-run HTTP
  data from a separate smoke run. Confirmed the new report contains the
  180-second Soak label and no smoke-only or fixed 3-second label.
- HTML generation remains an explicit separate command; the performance runner
  currently creates JSON, logs and SUMMARY.txt automatically.

## GitHub publication preparation (2026-12-06)

- Created the public repository `https://github.com/tabrizimoeen/rustbalancer`
  on the user's requested account. GitLab remains the existing origin.
- Prepared the current source, CI workflow, performance tooling and two selected
  completed benchmark reports for publication. IDE state, transient logs,
  screenshots and incomplete/generated runs remain ignored locally.
- The unchanged Rust sources previously passed all workspace gates in
  `benches/results/20261206-183519-883781Z/`. No Rust code or Cargo manifests
  changed in this publication-preparation step.
- Re-ran all nine Python harness tests successfully and passed the staged
  whitespace check. Scanned 324 historical Git blobs for GitHub/GitLab token
  and private-key signatures; no matches were found.
- The user completed local GitHub authentication through Git Credential
  Manager. Pushed `main` and its reachable history to the public GitHub remote;
  verified that GitHub's branch hash matched local commit `3a8ac4e`.
  The `origin` remote still points to GitLab; `github` is a separate remote.
  GitHub-hosted CI execution is separate from the already-passed local checks.

## README benchmark summary (2026-12-07)

- Added the completed 2026-12-06 HTTP and six-algorithm TCP benchmark tables
  near the top of README.md for the GitHub repository landing page. Included
  workload settings, raw-data/report links, overload interpretation, short
  Soak scope and the Modern Standby interruption.
- This is a documentation-only change; no workloads were rerun and no new
  performance measurements or Rust/Cargo changes were introduced.
- Checked all nine table rows against the saved JSON, verified the local
  report/data links and section placement, and passed `git diff --check`.

## Bilingual issue backlog (2026-12-07)

- Created English GitHub counterparts for the seven Persian GitLab optimization
  issues. Both trackers have reciprocal links and stable mirror markers. Verified
  all seven pairs by reading both APIs, including open state, English GitHub
  content, backlog/priority labels and dependency references.
- Added the paired issue workflow to AGENTS.md and documented issue mappings and
  an unattended synchronization design in docs/issue-mirroring.md. These local
  documentation edits have not been committed or pushed. No webhook, scheduled
  synchronization service or Git repository mirror was configured.
- Documentation-only: no Rust source or Cargo manifest changes, so Graphify was
  not regenerated and no performance workload was rerun.
- Verification: git diff --check and cargo fmt --all -- --check passed.
  cargo check --workspace --all-targets failed with exit 101 because link.exe is
  not available in the current Windows shell. Clippy, tests and release build
  were not run after this prerequisite failure; no new Rust validation success
  is claimed. The existing build environment was not modified.

## One-command publication to both hosts (2026-12-07)

- Configured this checkout's local Git settings with two origin push URLs
  (GitLab and GitHub), and remote.pushDefault=origin. Fetch/pull still uses GitLab.
  This is local dual-destination publication, not unattended server-side mirroring.
- A dry-run succeeded, followed by one plain git push. GitLab advanced from
  cc06e5d to 36ad843; GitHub was already current. Independently read both main
  refs with git ls-remote and verified both equal local HEAD:
  36ad84388b01d5ca435fe042724477c3507a120e.
- Documented commands, partial-failure behavior and local-only scope in AGENTS.md
  and docs/issue-mirroring.md. These documentation changes remain uncommitted.
- No Rust/Cargo changes, new performance measurements, force pushes, issue-sync
  service or server mirror configuration. Documentation whitespace verification
  passed; Rust gates were not rerun for this local Git configuration change.

## User thirty-minute Soak results prepared for publication (2026-12-07)

- Located the completed user run at
  `benches/results/20261207-061855-750961Z/`. Its saved summary reports PASS
  for formatting, locked workspace check, strict all-features Clippy, tests,
  release build, HTTP endurance and all 18 TCP measurements.
- HTTP Soak ran for 1,800.006 seconds with 16 clients: 56,397,429 successful
  responses, zero completed errors, 31,331.8 requests/s, p95 0.9 ms and
  p99 1.8 ms. Sixteen requests were unfinished at the measurement deadline.
  All 60 resource samples recorded RSS of 17,460 KiB; file descriptors ranged
  from 43 to 44 (first/last 44/43). HTTP recovery also had zero errors.
- TCP completed 1,881,369 successful measured responses across six algorithms
  and three repetitions, with zero completed errors. HTTP and TCP record the
  same binary SHA-256. These are shared-host WSL2 loopback measurements in an
  isolated network namespace, with one worker and 1 KiB responses. They describe
  this workload and duration; production capacity remains unmeasured.
- Updated README.md to summarize this run and link its raw HTTP/TCP JSON,
  quality-gate summary and SUMMARY.txt. Selected those four artifacts for Git
  inclusion in .gitignore. The earlier HTML report remains explicitly labeled
  as the separate 2026-12-06 run; no new performance workload was run here.
- Updated the existing baseline issue pair (GitLab 1 in Persian, GitHub 1 in
  English), checked the thirty-minute Soak item, and recorded equivalent evidence
  and pending-publication status. Read both issues back and verified exact body
  matches and equivalent open states; other baseline/profile work remains open.
- Verified all nine README measurement rows against raw JSON, local artifact
  links, suite PASS flags, binary identity, and absence of token/private-key
  signatures in the four selected artifacts. No Rust source or Cargo manifests
  changed, so Graphify regeneration was not required.
- Re-ran all required gates in Ubuntu WSL for this publication preparation:
  `cargo fmt --all -- --check`, locked workspace/all-targets check, locked
  workspace/all-targets/all-features Clippy with `-D warnings`, locked
  workspace/all-features tests, and locked workspace release build all exited
  zero. Fresh verification logs are local to WSL at
  `/tmp/rustbalancer-soak-publication-checks/`. `git diff --check` also passed.

## Retain only the thirty-minute run (2026-12-07)

- At the user's request, retained only the four published files from
  `benches/results/20261207-061855-750961Z/`: SUMMARY.txt, summary.json,
  endurance.json and algorithms.json. Removed older tracked reports, incomplete
  runs, screenshots and temporary logs, including redundant logs/JSONL from the
  retained run. Earlier status entries describe historical artifacts that have
  now been removed from the current checkout; their committed versions remain
  in Git history.
- Removed the old HTML link from README.md, updated the performance guide to
  use the retained text report, and limited .gitignore publication exceptions
  to this run. Existing source, tests, tools, graph outputs, IDE preferences and
  the pre-existing untracked docs/issue-mirroring.md were preserved.
- Removed local build output, Python bytecode cache and root build.log/wsl
  scratch files. Three directories under target/verification/python remain
  inaccessible due to filesystem permissions, including to root in WSL; their
  contents and remaining size could not be inspected. The prior inventory
  measured accessible target files at approximately 2.6 GiB.
- Documentation/artifact cleanup only: no Rust or Cargo changes and no graph
  regeneration. The complete Rust gates passed immediately before this cleanup
  in the preceding publication preparation. They were not rebuilt after
  deleting target, to avoid recreating the removed build output.
- Cleanup verification: formatting and staged whitespace checks passed; retained
  JSON PASS flags and README report links were verified. Git's tracked report
  list and the current results directory both contain only the four retained
  files.

## Priority P1 baseline matrix, issue 1 (2026-12-08)

- Read the backlog and selected P1 baseline/observability ahead of dependent P2
  TCP selection, HTTP pools/health and P3 routing/body optimization. Per user
  preference, future planning reads the English GitHub backlog; counterpart
  reads are reserved for preserving edits during paired updates.
- Added tools/baseline_http.py: nine sequential, one-factor HTTP/1.1 keep-alive
  scenarios with rotated order and three repetitions. The runner records CPU
  model, OS, commit, dirty paths, working-diff digest, child commands and raw
  report paths, and preserves a failed summary on timeout/interruption.
- Added bounded --workers/--backends options to endurance_http.py (defaults
  remain 1/3), and Linux cumulative proxy user+system CPU seconds to resource
  samples. Documented timing scope and limits in benches/README.md.
- Ran 27 measurements on Intel Core i7-13700H / WSL2 in an isolated network
  namespace. Each used five seconds of warmup and five measured seconds, with
  max_in_flight=128. All 27 passed, with zero completed load errors. CPU samples
  were present. Median successful RPS / median per-run p99 ms were:
  base 19,878.6 / 2.1; workers2 18,114.2 / 1.8; workers4 16,379.4 / 2.4;
  body16k 16,037.2 / 2.7; body64k 9,382.0 / 3.9; clients1 1,005.2 / 1.8;
  clients64 19,568.7 / 8.4; backends1 16,374.8 / 2.8;
  backends8 20,100.9 / 2.0. Baseline is 1 worker, 1 KiB, 16 clients, 3 backends.
- These short exploratory measurements establish harness coverage; they do not
  establish a performance improvement, statistical significance or a preferred
  worker count. Client/backend CPU and host suspend were not independently
  profiled. HTTP/2, TLS, slow backends, allocation/CPU call-stack profiles and
  instrumentation overhead remain open in issue 1; issue 1 is not complete.
- Raw reports and logs remain outside the repository at
  /home/user/.cache/rustbalancer-baseline-20261208/. The published thirty-minute
  run is unchanged. Build cache is outside the checkout at
  /home/user/.cache/rustbalancer-target/.
- Validation: formatting, locked workspace/all-targets check, strict locked
  all-features/all-targets Clippy, locked workspace/all-features tests and locked
  workspace release build all passed. Gate logs are at
  /home/user/.cache/rustbalancer-validation-20261208/. All 11 Python tests passed,
  including /proc comm parsing and child-timeout/interruption report retention.
  An initial mock test failed because it intercepted platform subprocess calls;
  scoping the platform mock fixed that test. No Rust/Cargo changes, so no graph
  regeneration was required.

- Issue tracking update: English GitHub issue 1 was updated and read back via
  API after connected tracker tools became unavailable in the session. GitLab
  issue 1 could not be updated: its locally stored Git credential returned HTTP
  401 for the issue API, including a retry with PRIVATE-TOKEN authentication.
  After the user re-enabled the GitLab plugin, the existing issue 1 was updated
  with equivalent Persian progress and its exact description was read back and
  verified on 2026-12-08. The paired update is now complete; no duplicate issue
  was created. The issue remains open. Source changes
  are local on codex/p1-baseline-matrix; no code push was performed for this phase.

## P1 HTTP observability, issue 2 (2026-12-08)

- Added fixed atomic histograms for global/backend header latency, logical
  transfer lifetime and global connector-future duration. Connector timing
  includes resolution/connection work and excludes pool reuse; it is not a pure
  TCP syscall timer. Global header timing includes local error responses.
- One shared transfer follows the admitted header future, upload, download and
  WebSocket tunnel. The final owner releases one active gauge and records one
  terminal outcome: timeout > failure > cancellation > normal completion.
  Body completion is local observation, not proof of client receipt. Added
  explicit local capacity rejection and connector error/cancellation counters.
- Admin now owns per-protocol/backend metric state in its routing snapshot.
  Backend slot/protocol labels are bounded (at most 512 current entries); no
  URL, address, generation or client label is exported. Counters reset on reload,
  only current slots are scraped, and retired state survives only for live
  transfers. The authenticated status response includes current slot mapping.
  Existing metric fields remain compatible. Dashboard cards now distinguish
  active/transmission-error counts from HTTP 5xx responses.
- Added ADR 0009 and precise metric definitions, including cancellation, reload
  and management-traffic scope. Reused the workspace tower dependency for an
  observed Hyper connector; dependency directions remain acyclic. No unsafe,
  automatic replay, synchronous locks across awaits or body buffering added.
- Focused tests cover successful/truncated streams, cancellation before/after
  headers, header/body/tunnel deadlines, capacity rejection/permit release,
  HTTP/2 gRPC trailers, WebSocket half-close and exact-once logical outcomes.
  A 100-snapshot test confirms retired backend deallocation; another confirms
  shared routes reuse state and protocols remain distinct. Admin integration
  assertions verify Prometheus header counts exclude management requests.
- All required Ubuntu WSL gates passed: formatting, locked workspace/all-targets
  check, strict all-targets/all-features Clippy, all 54 Rust tests and release
  build. Initial Clippy caught a needless borrow, which was fixed before the
  successful full run. Logs: /home/user/.cache/rustbalancer-metrics-validation-20261208/.
  Dashboard JavaScript syntax and whitespace checks also passed. Windows
  compilation was not rerun; production code uses portable standard/Tokio APIs.
- Regenerated graph.json, graph.html and GRAPH_REPORT.md with code-only Cargo
  extraction and cluster-only --no-label (899 nodes / 1,924 edges). Used the
  already-installed Graphify 0.9.128: downloading README's pinned 0.9.127 failed
  due to network timeout and its wheel was not cached. Restored 0.9.128 offline
  after the unsuccessful forced install. Generated text line endings normalized
  to LF; graph contents were generated by Graphify.
- Measured before/after with the preserved pre-change binary and the new release
  binary: one worker, 16 clients, 3 backends, max_in_flight=128, isolated network
  namespace, 5-second warmup plus 10-second load, three repeats per binary/body
  size, alternating binary order between repeats. All 12 runs passed with zero
  completed load errors. Medians of per-run values:

  | Body | Binary | RPS | p99 ms | Proxy CPU % of one core | Last RSS KiB |
  | --- | --- | ---: | ---: | ---: | ---: |
  | 1 KiB | Before | 34,118.9 | 1.2 | 85.21 | 8,008 |
  | 1 KiB | After | 35,188.3 | 1.0 | 87.11 | 8,204 |
  | 64 KiB | Before | 15,878.2 | 2.4 | 80.55 | 10,204 |
  | 64 KiB | After | 16,142.1 | 2.4 | 82.00 | 10,444 |

- CPU is calculated from cumulative proxy CPU deltas between first/last load
  samples, excluding client/fixture CPU. These short shared-host results do not
  isolate instrumentation cost or establish statistical significance or a
  throughput improvement. CPU utilization and RSS medians increased modestly;
  no throughput penalty was demonstrated by these measurements. Before/after
  hashes, exact commands, individual results and logs are outside the checkout
  at /home/user/.cache/rustbalancer-metrics-comparison-20261208/. The published
  thirty-minute artifacts were preserved without adding another report to Git.
- Updated GitHub issue 2 in English and its existing GitLab counterpart in
  Persian, preserving priority/dependencies and unrelated metadata. All seven
  acceptance checklist items are checked for the local implementation. Read
  both descriptions back and verified exact matches and equivalent open states;
  both explicitly remain open awaiting publication/review. Source is on local
  branch codex/http-observability; no code was pushed in this task.

## Protocol baseline and instruction/allocation profiles, issue 1 (2026-12-11)

- Added Linux/WSL protocol_baseline.py for direct/proxied HTTP/1.1, direct/proxied
  h2c, HTTP/1.1 and HTTP/2 over downstream TLS, and a 20 ms delayed backend.
  Uses h2load, curl protocol/payload/certificate preflight and temporary fixtures.
  HTTP/2 uses nghttpd upstream; HTTP/1.1 uses Python. These fixture differences
  prevent interpreting rates as a controlled protocol ranking. Bulk requests
  validate HTTP status/completion; full payload checking is preflight-only.
- Native runs use 16 clients, one stream per client, one worker/backend and
  1 KiB GET responses, with separate five-second warmup and 30-second measured
  invocations. Per-request TSV is file-size-limited, streamed into bounded
  histograms and removed. Raw stdout retains started/done/succeeded/error counts;
  medians/ranges are descriptive per-run statistics, not pooled percentiles.
- Added separate HTTP instruction/allocation profiles and tcp_profile.py for
  fresh-connection TCP profiling. All 15 profile workloads completed: Callgrind
  plus two DHAT sizes for HTTP/1.1, h2c and three TCP algorithms. Profile binary
  is optimized release with debug information, built outside the checkout.
- HTTP/1.1 Callgrind recorded 230,732,488 total instructions for the 5,000-request
  workload including startup/readiness/shutdown; h2c recorded 422,320,522.
  These are instruction counts, not native cycles or wall-time comparisons.
  For HTTP/1.1, self-cost attributed directly to routing source was 135,159
  instructions (0.059%), body wrapper source 755,151 (0.327%) and connector
  source 89,205 (0.039%). Inlining/library attribution excludes additional work,
  so these do not partition the full semantic cost. The largest individual
  self-cost was memcpy (6.06%). This one-route case does not establish lookup
  cost for large routing tables.
- DHAT totals for 100/5,000 HTTP requests were 2,863,918/92,614,421 allocated
  bytes and 3,006/98,773 blocks for HTTP/1.1; 2,095,307/56,598,263 bytes and
  3,760/142,323 blocks for h2c. Approximate incremental deltas per additional
  request were 18,316 bytes/19.54 blocks and 11,123 bytes/28.28 blocks respectively.
  They include workload/startup/teardown variation and are not universal
  allocation contracts. HTTP/1.1 DHAT global-peak live requested heap was
  1,147,391 bytes; end-of-process allocations alone do not prove a leak.
- Three-backend TCP profiles covered Least Connections, Weighted Least
  Connections and Consistent Hash: 1,000 requests under Callgrind, and 100/1,000
  under DHAT, per algorithm. All used new connections, equal weights and one
  source IP, not a fairness test. Total instruction counts were 38,411,337,
  38,408,760 and 38,904,723. Direct balancing-source self-attribution was
  0.448%, 0.447% and 0.409%. Estimated allocation deltas were approximately
  18.1 KiB and 8.5 blocks per connection including transport/runtime. This
  small-pool result does not justify an optimization; issue 3 must measure
  larger pools before changing selection/failover behavior.
- Installed Valgrind 3.26.0, nghttp2 client/server 1.68.0 and their required
  packages in WSL (approximately 97 MB installed). Profiling/build caches and
  raw reports are outside Git. HTTP/1.1 profiles are under
  /home/user/.cache/rustbalancer-valgrind-20261209/, HTTP/2 profiles under
  /home/user/.cache/rustbalancer-h2-profiles-20261211/ and TCP profiles under
  /home/user/.cache/rustbalancer-tcp-profiles-20261210/.
- Two native 21-run suites passed workload checks but Windows power audits
  found sleep/resume events, so both overall results are marked failed/ineligible
  for uninterrupted performance comparisons while preserving workload_passed.
  The second attempt acquired a temporary wake request but still had power
  events; this proves a successful API call alone is insufficient. No rates from
  these interrupted suites are used for a performance claim.
- Added a Windows wrapper with temporary system/display wake ownership,
  restoration in finally, AC preflight for non-smoke runs and Kernel-Power audit.
  It does not change persistent power settings or override manual sleep.
  On battery, Modern Standby may expire power requests after a grace period;
  see https://learn.microsoft.com/en-us/windows/win32/api/winbase/nf-winbase-powersetrequest.
  The final AC-powered suite at
  /home/user/.cache/rustbalancer-protocols-ac-20261211/ passed all 21 runs.
  Its successful Windows power audit found zero suspend/resume events from
  2026-12-11 04:13:46 to 04:26:24 UTC; initial AC line status was 1.
- The qualified suite completed 14,032,108 successful HTTP responses including
  direct references (5,766,684 through the proxy), with zero completed load
  errors. There were 336 started-but-not-done requests at client stop (16/run),
  excluded from successful-response latency percentiles. Medians of three
  per-run statistics follow; these are not pooled percentiles:

  | Case | Successful requests/s | p95 ms | p99 ms |
  | --- | ---: | ---: | ---: |
  | Direct HTTP/1.1 | 23,111.30 | 1.3 | 2.1 |
  | Proxy HTTP/1.1 | 15,051.73 | 3.0 | 5.7 |
  | Direct h2c | 66,729.60 | 0.5 | 1.0 |
  | Proxy h2c | 13,169.33 | 2.4 | 4.7 |
  | TLS HTTP/1.1 | 18,913.53 | 1.8 | 3.3 |
  | TLS HTTP/2 | 13,404.13 | 2.0 | 3.9 |
  | 20 ms slow backend | 703.77 | 25.3 | 27.5 |

- Run ranges show substantial shared-host variability: proxied HTTP/1.1 ranged
  from 12,330.87 to 23,909.70 successful requests/s. No statistically meaningful
  protocol/algorithm ranking or performance improvement is claimed. Direct
  references help expose fixture/client effects but do not isolate production
  proxy capacity. Hardware, OS, compiler, binary/source hashes, exact commands,
  resource samples and raw logs are retained with the qualified suite. Existing
  worker/body/concurrency/backend comparisons remain explicitly exploratory;
  larger-pool and many-route measurements belong to the dependent tasks.
- Validation: 15 Python tests passed, including SIGTERM failure-report
  persistence and child reaping, protocol fallback/corrupt-payload rejection,
  failed-stream exclusion and incomplete-output rejection. All required WSL
  Rust gates passed (formatting, locked workspace/all-targets check, strict
  all-features/all-targets Clippy, all 54 tests and release build). Logs are at
  /home/user/.cache/rustbalancer-protocol-final-validation-20261211/.
  Windows wrapper smoke covered all seven cases with zero power events;
  child-failure wake restoration and PowerShell syntax checks passed.
- No Rust source/Cargo changes in this phase, so Graphify regeneration was not
  required. The published thirty-minute artifacts and the pre-existing untracked
  docs/issue-mirroring.md remain unchanged.
- Publication follow-up: pushed codex/protocol-baseline-profile to both hosts
  at the user's request. Independently read both remote branch refs and verified
  both matched implementation commit e381d643fb334a85015aaca81d9e1f0c795f1f46.
  After tracker tools returned, updated existing GitHub issue 1 in English and
  GitLab issue 1 in Persian. Read both back and verified equivalent progress,
  six completed work items and open states awaiting review/merge. Preserved
  unrelated metadata and mirror links; no duplicate issue or main merge.
  The earlier external pending-issue-update.json is historical; its update has
  now been applied to the existing pair.

## Main integration (2026-12-11)

- At the user's request, fast-forwarded main from 72bec11 to 995ed27, bringing
  the baseline matrix, HTTP observability and audited protocol/profiling work
  into the mainline without conflicts or new runtime changes. Pushed through
  the paired origin configuration and independently verified both hosts' main
  refs matched 995ed2791d5cf9e1e2c7d5a60bf5e02c33f35085.
- Revalidated the integrated tree in Ubuntu WSL: all 15 Python tests, formatting,
  locked workspace/all-targets check, strict all-features/all-targets Clippy,
  all 54 Rust tests and workspace release build passed. Logs are outside Git
  at /home/user/.cache/rustbalancer-merge-validation-20261211/.
- Closed existing issue pairs 1 and 2 in both trackers, with equivalent English
  GitHub and Persian GitLab merge notes. Read all four back and verified closed
  state and matching descriptions. Removed only the related backlog label;
  preserved priority and other labels, comments and reciprocal mirror markers.
- No force pushes, branch deletions, new performance workloads or Rust/Cargo
  edits in the integration step. Existing generated graph remains applicable.
  The pre-existing untracked docs/issue-mirroring.md was preserved.

## TCP selection optimization — issue 3 (2026-12-11)

- Implemented locally on codex/tcp-selection from main 04127b8. LC/WLC retain frozen
  load counts and rendezvous retains frozen scores; the first candidate uses
  O(n) selection and full fallback ranking is deferred until needed. Original
  rotated load-read/tie order, weights, hash identities and health checks remain.
- Added an original-sort oracle over 3/32/256 backends with changing active
  counts, weighted ties, repeated iterators and filtered fallback. Added a
  Criterion first/full-fallback benchmark and a sequential native/DHAT study.
- Preliminary and deliberately canceled measurements are excluded. Final
  Criterion run is /home/user/.cache/rustbalancer-selection-final3.log;
  native/allocation comparison is retained outside Git at
  /home/user/.cache/rustbalancer-selection-study-final/.
- Criterion mean estimates (nanoseconds, before -> after) below include
  selection, candidate consumption and destruction. Each of 18 cases used
  30 samples, one-second warmup and two-second measurement, on the same WSL
  host with no concurrent study/build. Frozen mixed loads and weights isolate
  ranking cost; these numbers are not end-to-end connection capacity.

  | Pool | Algorithm | First candidate ns | Full fallback ns |
  | --- | --- | ---: | ---: |
  | 3 | LC | 124.9 -> 59.9 | 139.3 -> 113.6 |
  | 3 | WLC | 124.4 -> 74.2 | 115.9 -> 136.3 |
  | 3 | Rendezvous | 236.5 -> 50.5 | 117.8 -> 144.9 |
  | 32 | LC | 976.3 -> 263.3 | 862.1 -> 1246.9 |
  | 32 | WLC | 1041.2 -> 261.9 | 941.1 -> 1331.8 |
  | 32 | Rendezvous | 858.3 -> 304.9 | 737.6 -> 778.2 |
  | 256 | LC | 8954.6 -> 1451.4 | 6947.0 -> 8399.9 |
  | 256 | WLC | 10781.0 -> 1932.6 | 11446.6 -> 13901.5 |
  | 256 | Rendezvous | 10176.9 -> 2498.1 | 7560.4 -> 7638.3 |

- First-candidate means improved 40.3–83.8%; Criterion detected improvement
  in all nine first-candidate cases. Full fallback pays for both the initial
  scan and deferred snapshot-to-score conversion: LC/WLC at 32/256 regress
  20.9–44.6%, rendezvous/3 regresses 23.0%; WLC/3 and rendezvous/32/256 changes
  were not significant at Criterion's 0.05 threshold. LC/3 improved 18.5%.
  Initial fallback variants with much larger regressions were rejected.
  Accept this tradeoff only for the usual successful first dial: unhealthy
  pools can traverse fallback on every connection. Scores stay frozen across
  awaits and full ordering is identical to the old sort. Raw estimates and
  samples are copied to the external study's criterion/ directory.
- Native comparison: six sequential suites, each three algorithms x three
  repetitions, 32 clients/source IPs, equal weights, one validated 1 KiB HTTP
  response per new TCP connection, one Tokio worker and logging off. Each run
  had one-second warmup plus five measured seconds; before/after order was
  reversed for pool 32. All 54 runs passed, totaling 1,304,004 completed
  successful responses and zero completed errors. Another 1,422 in-flight
  requests at the stop boundary were censored, excluded from percentiles.
  Medians of per-run statistics (not pooled percentiles), before -> after:

  | Pool | Algorithm | conn/s | p99 ms | Proxy CPU us/completed connection |
  | --- | --- | ---: | ---: | ---: |
  | 3 | LC | 3496.5 -> 5112.2 | 19.5 -> 11.8 | 263.59 -> 169.33 |
  | 3 | WLC | 4784.2 -> 4998.0 | 14.1 -> 12.1 | 180.94 -> 159.61 |
  | 3 | Rendezvous | 4121.2 -> 4894.4 | 15.7 -> 14.0 | 210.01 -> 169.93 |
  | 32 | LC | 4260.8 -> 4905.5 | 15.0 -> 14.2 | 196.12 -> 172.81 |
  | 32 | WLC | 4611.1 -> 5120.0 | 14.8 -> 12.5 | 208.10 -> 165.18 |
  | 32 | Rendezvous | 4934.9 -> 5294.6 | 10.6 -> 12.4 | 176.36 -> 150.85 |
  | 256 | LC | 4830.6 -> 5325.3 | 11.7 -> 11.5 | 175.50 -> 146.04 |
  | 256 | WLC | 4769.6 -> 5322.8 | 15.5 -> 11.2 | 175.55 -> 153.63 |
  | 256 | Rendezvous | 5011.7 -> 5423.0 | 12.3 -> 9.4 | 172.23 -> 143.42 |

- CPU is approximate process CPU sampled from /proc between the final warmup
  and measured-load samples, divided by completed connections; it is not
  isolated selection CPU. Client, fixture and proxy share the host. Short,
  sequential runs do not isolate frequency/thermal/background effects and
  cannot attribute all differences to this change. Native data are descriptive,
  not a production-capacity or statistical speedup claim. In particular,
  rendezvous/32 p99 increased, despite the lower isolated ranking cost.
- DHAT: 36 profiles, 100 and 1000 completed new connections per algorithm,
  pool and binary. Whole-proxy allocation slopes, (total1000-total100)/900,
  include task/I/O allocations and are estimates rather than exact allocator
  counts for the selector alone. Before -> after:

  | Pool | Algorithm | Allocated blocks/connection | Allocated bytes/connection |
  | --- | --- | ---: | ---: |
  | 3 | LC | 8.49 -> 7.50 | 18561.21 -> 18547.80 |
  | 3 | WLC | 8.50 -> 7.51 | 18562.77 -> 18547.56 |
  | 3 | Rendezvous | 8.50 -> 7.50 | 18515.02 -> 18545.07 |
  | 32 | LC | 8.51 -> 7.51 | 20187.13 -> 18780.09 |
  | 32 | WLC | 8.50 -> 7.50 | 20186.77 -> 18779.34 |
  | 32 | Rendezvous | 8.50 -> 7.52 | 19675.45 -> 18778.84 |
  | 256 | LC | 9.50 -> 7.50 | 45017.67 -> 20570.56 |
  | 256 | WLC | 9.50 -> 7.50 | 45018.56 -> 20571.73 |
  | 256 | Rendezvous | 8.51 -> 7.49 | 28634.06 -> 20570.20 |

- The successful path saves approximately one allocation, or two for LC/WLC
  at 256 (stable-sort scratch). Larger pools also reduce allocated bytes.
  Rendezvous/3 allocates about 30 more bytes/connection despite one fewer
  block; constant iterator/task metadata is a real small-pool tradeoff.
  Selection retains at most 256 x 8 snapshot bytes on this 64-bit host;
  fallback additionally retains at most 256 x 8 index bytes, plus temporary
  score/sort scratch that is freed before returning a fallback candidate.
- Windows power audit passed: AC line status 1, temporary wake request,
  successful event-log query and zero suspend/resume events between
  15:00:45 and 15:07:46 UTC. All 12 study steps passed. Binary SHA-256:
  before a485342cc69b24940586e3a91060089c7c9123eb35435234b15704a8e1d39de5;
  after cdeddcbdbef74911bf04f2d229f866fb8d25b12336364e930b44cf5d5368dcde.
- Final verification passed in Ubuntu WSL: formatting, locked workspace check
  with all targets, strict all-target/all-feature Clippy, all 57 Rust tests,
  all 15 Python tests and workspace release build. New tests cover equal-load
  tie fairness, forced rendezvous-score collisions and real refused-dial,
  passive-health skipping and half-close exchanges for all three algorithms.
  Selection is 40 bytes and Candidates is 32 bytes on this 64-bit target,
  both bounded by the tests at 64 bytes. Final release SHA-256 exactly matches
  the measured after binary above. Logs:
  /home/user/.cache/rustbalancer-selection-final-gates-v2/.
- During verification, the existing protocol cancellation test exposed a
  child-start ownership race; cancellation is now deferred until the load PID
  is owned, then cleanup kills and reaps it. The existing cancellation test
  passes with that fix. An initial new transport-test check failed because
  it imported a non-dependency directly; the final test uses Config's public
  API instead and adds no transport dependency.
- Regenerated Graphify with the README extract/cluster commands, installed CLI
  0.9.129 (rather than the README's 0.9.127 install pin): 949 nodes, 2124 edges,
  52 communities and Cargo's 11 nodes/18 edges. Normalized generated outputs
  to LF; diff whitespace and PowerShell wrapper syntax checks passed.
- No publication of this branch yet. Preserve the existing thirty-minute report
  and pre-existing untracked docs/issue-mirroring.md.
- Updated existing issue 3 in English on GitHub and its linked Persian issue 3
  on GitLab, completed all four work checkboxes and recorded equivalent
  measurements/tradeoffs. Read both back and verified matching content and
  open states awaiting publication/review; GitLab trims the final newline.
  Preserved titles, priority, labels, comments and reciprocal mirror markers.

## TCP selection publication and integration (2026-12-12)

- At the user's request, published codex/tcp-selection through origin's paired
  push URLs. Independently verified GitHub and GitLab branch refs matched
  38e4299ec83d10c8bd32c31da31cbb402e16357f.
- Fast-forwarded main from 04127b8 to 38e4299 without conflicts, pushed through
  the same paired configuration and independently verified both hosts' main
  refs matched the implementation commit. No force pushes or branch deletions.
- Revalidated the integrated tree in Ubuntu WSL: formatting, locked workspace
  check with all targets, strict all-feature/all-target Clippy, all 57 Rust
  tests, all 15 Python tests and workspace release build passed. Actual logs:
  /home/user/.cache/rustbalancer-selection-merge-validation-20261212/.
- Updated and closed existing GitHub issue 3 in English and its linked GitLab
  issue 3 in Persian. Read both back and verified equivalent integration notes,
  all four completed work items and closed states. Removed only backlog labels;
  preserved priority, other labels, comments and reciprocal mirror markers.
- This integration adds no runtime changes or new performance measurements.
  The generated graph remains applicable. The existing thirty-minute artifacts
  and pre-existing untracked docs/issue-mirroring.md were preserved. This
  documentation follow-up records the verified integration above.

## Known limitations

- The HTTP listener accepts HTTP/1.1 and HTTP/2 over optional downstream TLS. Upstreams still use cleartext HTTP/1.1 or h2c. WebSocket upgrades use HTTP/1.1. gRPC is passed through over HTTP/2, with direct HTTP errors on proxy failures. HTTP/2 extended CONNECT remains future work.
- Rate limiting is global per HTTP proxy process. The local dashboard and Prometheus metrics describe the HTTP listener. Atomic reload applies to HTTP routes. Listener configuration, credentials and TLS material require a restart.
- HTTP routes rotate per request across configured upstreams. Active health tracking and HTTP request retries remain outside the HTTP pool implementation. TCP mode provides separate balancing and checks.

- One Layer 4 listener and one backend pool. Each upstream requires a numeric IP address and new TCP connection.
- A backend that fails after connect closes the session. Health checks are opt-in and measure TCP connection success. They do not measure application-level readiness.
- The timeout is a maximum session lifetime. Idle timeouts and per-backend connection caps are outside the current configuration.
- Configuration rejects direct self-references and wildcard loopback references. Network aliases, local interface addresses reached through a wildcard bind, and NAT require separate deployment validation.
- Production workload capacity, Windows performance, and Docker runtime performance remain unmeasured.

## Deployment verification pending

- Restore Docker Desktop responsiveness on the development machine; WSL itself
  now starts and the native Linux verification gates pass.
- Run the image and Compose stack on a host with a Docker daemon.
- Validate the intended configuration and workload on staging infrastructure before production deployment.
