# Benchmarks

## Run the complete suite yourself

See [the step-by-step performance guide](../docs/performance-testing.md) for
Windows/WSL and Linux commands, acceptance criteria, and report interpretation.
From PowerShell at the repository root:

```powershell
.\tools\test-performance.ps1 -Suite all -SoakMinutes 30 -Verify
.\tools\test-performance.ps1 -Suite algorithms -Repeats 3
```

From Linux or inside Ubuntu WSL:

```sh
python3 tools/run_performance.py --suite all --soak-minutes 30 --verify
python3 tools/run_performance.py --suite algorithms --repeats 3
```

Each invocation builds the release binary and creates a new dated directory under
`benches/results/` with `SUMMARY.txt`, logs, machine-readable results and an exit
status. `--skip-build` reuses an existing binary. `--smoke` only verifies the
harness with short durations; it is not evidence of endurance or capacity.

The three HTTP scenarios and the six TCP algorithm benchmarks run sequentially.
HTTP currently supports Round Robin only. Algorithm benchmarks use TCP mode, a
fresh connection for every request, 32 loopback source IPs, three repetitions,
and equal backend weights by default. Use `--weights 5 2 1` for a separate weighted
scenario. Weighted least-connections shares depend on live occupancy; they need
not match the configured weights in a short-connection workload.

## HTTP baseline matrix

After building release, run the sequential HTTP/1.1 keep-alive matrix on Linux
or WSL. Use an output directory outside this checkout to preserve the policy of
keeping only the published thirty-minute run in Git:

```sh
python3 tools/baseline_http.py --rustbalancer target/release/load-balancer \
  --output /tmp/rustbalancer-baseline --seconds 30 --repeats 3
```

The nine cases change one variable at a time: 1/2/4 workers, 1/16/64 KiB
responses, 1/16/64 clients and 1/3/8 backends. All use max_in_flight=128.
Each child warms up for five seconds. Case order rotates between repetitions;
execution is sequential. `--smoke` uses one repetition and one-second measured
phases and is only a harness check. matrix.json records the commit, dirty file
names, working-diff digest, CPU model, OS and child commands. Each raw report
contains binary SHA-256, resource samples, errors, deadline-censored requests
and successful-response latency histograms. `cpu_seconds` is cumulative proxy
user+system CPU time from Linux /proc, in seconds; it excludes fixture/client
CPU and includes startup/warmup when sampled cumulatively. RSS is in KiB.
This matrix does not cover HTTP/2, TLS, allocation profiling or instrumentation
overhead; those remain separate baseline work. No host-suspend detection is
provided. Do not compare cases interrupted by sleep or competing workloads.

## Protocol baseline and profiling (Linux/WSL)

Install `nghttp2-client`, `nghttp2-server`, `valgrind`, OpenSSL and a curl build
with HTTP/2 support. Keep outputs outside the checkout:

From Windows, prefer the PowerShell wrapper. It holds a temporary system/display
wake request for the child process lifetime and restores the previous thread
state in finally. It also records a Kernel-Power event audit in results.json
and fails if sleep/resume events occurred or the event log could not be checked:

```powershell
.\tools\test-protocols.ps1 -RustBalancer /path/to/load-balancer `
  -OutputDirectory /tmp/rustbalancer-protocols -Seconds 30 -Repeats 3
```

This does not change persistent power settings or prevent explicit manual sleep.
Wrapper JSON preserves `workload_passed` separately; overall `passed` also
requires a successful, uninterrupted power audit.
Non-smoke Windows runs require AC power. On battery, Modern Standby can expire
power requests after a limited grace period; a successful wake API call does not
prove an uninterrupted run. See [Microsoft's power-request semantics](https://learn.microsoft.com/en-us/windows/win32/api/winbase/nf-winbase-powersetrequest).
Direct Linux/WSL invocation below does not provide the Windows wake/event guard.

```sh
python3 tools/protocol_baseline.py --rustbalancer target/release/load-balancer \
  --output /tmp/rustbalancer-protocols --seconds 30 --repeats 3
```

Seven cases run sequentially in rotated order: direct HTTP/1.1, proxied
HTTP/1.1, direct h2c, proxied h2c, TLS HTTP/1.1, TLS HTTP/2, and a backend with
20 ms response delay. Defaults use 16 clients, one in-flight stream per client,
one worker, one backend and a 1 KiB GET response. Each measured h2load process
follows a separate five-second warmup. HTTP/2 cases use nghttpd as h2c upstream;
HTTP/1.1 uses the Python fixture. These fixtures differ, so protocol case rates
are not a controlled protocol ranking. Direct cases help expose client/fixture
ceilings but cannot isolate production proxy capacity on a shared host.

Preflight curl verifies protocol negotiation, the complete expected payload and
TLS identity against an ephemeral self-signed certificate. Bulk h2load checks
status/completion, not every payload byte. Raw stdout and JSON retain request
started/done/succeeded/error counts and successful-response p95/p99, computed
with fixed 0.1 ms buckets capped at 10,000 ms. Per-request TSV files are limited
to 128 MiB, parsed as streams and removed after aggregation. CPU/RSS/FD samples
cover the measured client lifetime; direct-case samples belong to the fixture,
not a proxy. RAM/CPU metadata describes what the Linux/WSL guest sees.

For separate instruction/allocation profiles, preserve a release build with
debug information (profiling output is not a native throughput measurement):

```sh
CARGO_TARGET_DIR=/tmp/rustbalancer-profile-target CARGO_PROFILE_RELEASE_DEBUG=1 \
  cargo build --locked --release --package load-balancer
python3 tools/protocol_baseline.py \
  --rustbalancer /tmp/rustbalancer-profile-target/release/load-balancer \
  --output /tmp/rustbalancer-http-profiles --mode profiles --requests 5000
python3 tools/tcp_profile.py \
  --rustbalancer /tmp/rustbalancer-profile-target/release/load-balancer \
  --output /tmp/rustbalancer-tcp-profiles --requests 1000 --pool-size 3
```

HTTP profiles use Callgrind for 5,000 requests and DHAT for 100 and 5,000.
Use `--profile-case h2c` for a separate HTTP/2 profile directory. Native results
include descriptive medians/ranges of per-run statistics, not pooled percentiles.
TCP profiles cover Least Connections and Consistent Hash by default, with a new
connection per request (`Connection: close`). Pool sizes 3/32/256 are supported.
DHAT allocation deltas between workloads are estimates including process/readiness
and teardown effects, not a universal allocation count per request. Callgrind
reports instructions, not native CPU cycles; inlining affects source attribution.
Inspect call stacks before attributing generic library work to a component.
Use `callgrind_annotate --inclusive=no --threshold=100 --auto=no FILE` and DHAT's
viewer/JSON. Files at process exit do not by themselves prove a memory leak.

`--smoke` on protocol_baseline runs one one-second measurement per case; it is
only a harness check. Profile smoke uses 200 requests (DHAT control remains 100).
Timeout/interruption or missing/corrupt summaries leave a failed results.json.
SIGTERM is handled as cancellation so child ownership and failed reports are
released/saved. The runner also rejects wall/monotonic clock gaps over one second;
that check alone cannot detect every kind of host/VM pause.
Host sleep and unrelated workloads must be checked separately before treating
comparisons as repeatable. These commands do not modify host network settings;
use the existing isolated-network wrapper when appropriate.

## Criterion microbenchmark

```sh
cargo bench --locked -p lb-routing --bench routing
```

The benchmark runs route lookup and selection of one of three HTTP upstreams for 1, 32 and 256 routes. It does not include networking. Add `-- --quick` for a short smoke run.

## HTTP load and comparison

On Linux or WSL, install Python 3.11 or newer and have `haproxy` and `nginx` on your PATH. Then run:

```sh
cargo build --locked --release --package load-balancer
python3 tools/compare_http.py --requests 30000 --clients 32 --repeats 3 \
  --compiler "$(rustc --version)" --output /tmp/rustbalancer-comparison.json
```

Use `--haproxy /path/to/haproxy` and `--nginx /path/to/nginx` for alternate binaries. For a RustBalancer-only stress run:

```sh
python3 tools/compare_http.py --targets rustbalancer --requests 100000 \
  --clients 128 --repeats 1 --warmup 2000 --output /tmp/rustbalancer-stress.json
```

The harness launches three identical loopback HTTP/1.1 backends and runs one proxy at a time against them. It uses one worker thread/process per proxy, persistent connections, one outstanding GET per client, a fixed response size, and a warm-up before each timed run. It rotates target order between repeats. TLS, compression, retries, and active health checks are off. It validates the status, body size, and payload of each response and checks that every proxy reaches all three backends. A wrong or missing response fails the run.

The reported RPS divides completed requests by timed runtime. Latencies are client round-trip times through complete response-body read. The JSON report contains per-run nearest-rank percentiles, per-backend counts, component versions, and the median of each run statistic. The direct target estimates the client and fixture ceiling. The same host runs the client, servers and proxy and can be the bottleneck. These measurements describe this workload and do not rank the proxies for other deployments.
