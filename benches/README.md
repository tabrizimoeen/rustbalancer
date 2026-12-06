# Benchmarks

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
