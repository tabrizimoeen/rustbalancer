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
