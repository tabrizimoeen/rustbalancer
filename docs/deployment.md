# Run and deploy RustBalancer

## Docker Compose demo

From the project root, with a running Docker Engine and the Compose plugin:

```sh
docker compose up --build --wait
```

Open [http://127.0.0.1:9080/](http://127.0.0.1:9080/) and refresh to see the selected backend. On WSL, enable Docker Desktop integration for your Ubuntu distribution if Docker runs through Docker Desktop. The published port is local to the host. To use a different host port, set `RUSTBALANCER_PORT` before starting Compose.

```sh
for i in 1 2 3 4 5 6; do curl -fsS http://127.0.0.1:9080/; done
docker compose logs proxy
docker compose down
```

The sample starts the HTTP proxy and three small HTTP/1.1 fixtures. The fixtures share the proxy container network namespace, so the sample can use the configured numeric loopback addresses. They listen on distinct unpublished ports. This topology is for a local demonstration using trusted fixtures. The functional health check sends a request through the proxy to one fixture. Health-check requests also participate in Round Robin, so they can interleave with the example curl calls. The management dashboard can still be run natively with `config/admin-example.toml`; the Compose demo publishes only the proxy data port.

The multi-stage image builds the locked Release binary and runs as UID/GID 65532. Compose drops capabilities, uses read-only filesystems and reserves 15 seconds for shutdown, including the configured 10-second proxy drain. The sample's bind to all container interfaces allows Docker port forwarding. The host publication binds only to `127.0.0.1`.

### Build download failures

Cargo `transfer too slow` or TLS EOF warnings alongside stalled Debian
`InRelease` downloads indicate network trouble during the image build. The log
alone does not identify whether the cause is DNS, a proxy, VPN, or the upstream
service. Docker builds use their own network and Cargo cache; a successful WSL
build does not establish that Docker can download the same dependencies.

The Dockerfile requires BuildKit (used by current Docker Compose). It retains
Cargo downloads in cache mounts, disables Cargo HTTP/2 multiplexing by default,
and sets a 120-second HTTP timeout with five retries. These are build arguments,
so they can be overridden without changing host Cargo settings. Debian downloads
use three retries and 30-second connection/data timeouts; an incomplete package
index update fails the build. TLS and package signature verification stay enabled.
See the [Cargo network settings](https://doc.rust-lang.org/cargo/reference/config.html#http)
and [Docker cache documentation](https://docs.docker.com/build/cache/optimize/#use-cache-mounts).

Stop a build still retrying the old Dockerfile, then retry from the repository root:

```sh
docker compose --progress plain build proxy
docker compose up --wait
```

Retain the build cache when retrying. For an unusually slow connection, override
the Cargo timeout with `docker compose build --build-arg CARGO_HTTP_TIMEOUT=300 proxy`.
Retries cannot repair a blocked connection. If both download steps still fail,
check Docker Desktop's proxy/VPN and DNS connectivity to `index.crates.io`,
`static.crates.io`, and `deb.debian.org`. Configure any required proxy for Docker
Desktop/builds as well as the host shell. Enable Ubuntu integration in Docker
Desktop if the `docker` command is unavailable inside WSL.

## Develop on Windows with WSL

Run the verification and build commands inside the Ubuntu shell when using WSL.
For a checkout on the Windows desktop, first change to its mounted path, for
example `/mnt/c/Users/User/Desktop/RustProjects/rustbalancer`. Use the Rust
toolchain installed inside Ubuntu:

```sh
cargo fmt --all -- --check
cargo check --locked --workspace --all-targets
cargo clippy --locked --workspace --all-targets --all-features -- -D warnings
cargo test --locked --workspace --all-features
cargo build --locked --workspace --release
python3 tools/compare_http.py --targets rustbalancer --requests 1000 \
  --clients 16 --repeats 1 --warmup 100 --output target/wsl-http-smoke.json
```

This produces the Linux executable `target/release/load-balancer`, which runs
inside WSL. Native Windows builds produce `load-balancer.exe` and separately
require Visual Studio C++ Build Tools and a Windows SDK. A missing Windows
`link.exe` does not prevent building inside WSL. Keep WSL verification results
separate from native Windows results.

## Deploy a native Linux service

1. Build with `cargo build --locked --release --package load-balancer` on a compatible Linux system. Install the binary at `/usr/local/bin/load-balancer` and copy an appropriate TOML configuration to `/etc/rustbalancer/config.toml`. Create an unprivileged service account named `rustbalancer` and grant read access to the configuration and any TLS PEM files.
2. Validate HTTP configuration with `load-balancer --config /etc/rustbalancer/config.toml check-http`. Use `check` for a TCP configuration. If management is enabled, supply the same token environment needed at startup. Use private upstream addresses and only publish the data-plane port intended for clients. Keep the management address on loopback.
3. Run the process under a service manager. For example:

```ini
[Unit]
Description=RustBalancer HTTP proxy
After=network.target

[Service]
User=rustbalancer
Group=rustbalancer
ExecStart=/usr/local/bin/load-balancer --config /etc/rustbalancer/config.toml run-http
Restart=on-failure
TimeoutStopSec=15
NoNewPrivileges=true
PrivateTmp=true
ProtectSystem=strict
ProtectHome=true

[Install]
WantedBy=multi-user.target
```

Use `run` in `ExecStart` for TCP mode. Set `TimeoutStopSec` above the configured drain timeout. If needed, add a systemd `EnvironmentFile` with restrictive permissions for the management token. Use trusted certificates and keep private keys outside the repository. For public HTTP traffic, either use RustBalancer's downstream TLS configuration or an existing TLS gateway on a trusted network segment.

## Verify before a rollout

- Check a request through the listener and confirm the upstream response and expected protocol. In HTTP mode scrape the authenticated local management metrics if enabled.
- Run a load test on a separate staging deployment with representative payloads, connection reuse and concurrency. The bundled [benchmark harness](../benches/README.md) measures a local synthetic workload.
- Verify graceful stop and replacement with active requests. Confirm failed route reload leaves the previous config active. Keep the previous binary/image and config together for rollback.

Review the [known limitations](../PROJECT_STATUS.md#known-limitations) when choosing deployment settings. The local benchmark and demo do not establish a production capacity limit.
