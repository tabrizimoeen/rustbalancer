"""Run a controlled local HTTP/1.1 comparison using the same three backends."""

import argparse
import asyncio
from collections import Counter
from contextlib import contextmanager
import http.client
import json
import math
import os
from pathlib import Path
import platform
import shutil
import socket
import statistics
import subprocess
import sys
import tempfile
import time

ROOT = Path(__file__).resolve().parents[1]
TARGETS = ("direct", "rustbalancer", "haproxy", "nginx")
REQUEST = b"GET / HTTP/1.1\r\nHost: localhost\r\n\r\n"


def available_ports(count):
    sockets = [socket.socket() for _ in range(count)]
    try:
        for candidate in sockets:
            candidate.bind(("127.0.0.1", 0))
        return [candidate.getsockname()[1] for candidate in sockets]
    finally:
        for candidate in sockets:
            candidate.close()


def configurations(directory, listener, upstreams, concurrency):
    addresses = [f"127.0.0.1:{port}" for port in upstreams]
    rustbalancer = directory / "rustbalancer.toml"
    rustbalancer.write_text(
        f"[http]\nlisten = '127.0.0.1:{listener}'\nmax_connections = {max(256, concurrency + 16)}\n"
        f"max_in_flight = {max(512, concurrency + 16)}\nidle_timeout_ms = 30000\n"
        '[[routes]]\npath_prefix = "/"\nprotocol = "http1"\n'
        f"upstreams = {json.dumps(addresses)}\n",
        encoding="utf-8",
    )
    haproxy = directory / "haproxy.cfg"
    haproxy.write_text(
        f"""global
    nbthread 1
    maxconn {max(256, concurrency + 16)}
defaults
    mode http
    timeout connect 1s
    timeout client 30s
    timeout server 30s
    retries 0
frontend local
    bind 127.0.0.1:{listener}
    default_backend upstreams
backend upstreams
    balance roundrobin
    http-reuse always
"""
        + "".join(f"    server upstream{index} {address} pool-max-conn 8 pool-purge-delay 30s\n"
                  for index, address in enumerate(addresses, 1)),
        encoding="utf-8",
    )
    nginx = directory / "nginx.conf"
    nginx.write_text(
        f"""worker_processes 1;
error_log stderr warn;
pid nginx.pid;
events {{ worker_connections {max(1024, concurrency * 3)}; }}
http {{
    access_log off;
    client_body_temp_path client_body;
    proxy_temp_path proxy_temp;
    fastcgi_temp_path fastcgi_temp;
    uwsgi_temp_path uwsgi_temp;
    scgi_temp_path scgi_temp;
    upstream targets {{
        {" ".join(f"server {address} max_fails=0;" for address in addresses)}
        keepalive 24;
        keepalive_timeout 30s;
    }}
    server {{
        listen 127.0.0.1:{listener};
        location / {{
            proxy_pass http://targets;
            proxy_http_version 1.1;
            proxy_set_header Connection "";
            proxy_set_header Host $http_host;
            proxy_next_upstream off;
            proxy_connect_timeout 1s;
            proxy_read_timeout 30s;
            proxy_buffering off;
        }}
    }}
}}
""",
        encoding="utf-8",
    )
    return rustbalancer, haproxy, nginx


@contextmanager
def running(command, directory, name, env=None, preexec_fn=None):
    path = directory / f"{name}.log"
    with path.open("wb") as log:
        process = subprocess.Popen(command, cwd=directory, env=env, stdout=log, stderr=log, preexec_fn=preexec_fn)
        try:
            yield process
        except (RuntimeError, OSError, ValueError) as exc:
            log.flush()
            raise RuntimeError(f"{name}: {exc}\n{path.read_bytes()[-3000:].decode(errors='replace')}") from exc
        finally:
            if process.poll() is None:
                process.terminate()
                try:
                    process.wait(timeout=12)
                except subprocess.TimeoutExpired:
                    process.kill()
                    process.wait()


def network_state():
    """Best-effort Linux diagnostics; never change host network settings."""
    result = {}
    for name in ("nf_conntrack_count", "nf_conntrack_max"):
        try:
            result[name] = int(Path(f"/proc/sys/net/netfilter/{name}").read_text())
        except (OSError, ValueError):
            result[name] = None
    try:
        result["network_namespace"] = os.readlink("/proc/self/ns/net")
    except OSError:
        result["network_namespace"] = None
    return result


def wait_ready(process, ports):
    deadline = time.monotonic() + 6
    last_error = None
    while time.monotonic() < deadline:
        if process.poll() is not None:
            raise RuntimeError(f"process exited with code {process.returncode}")
        try:
            for port in ports:
                connection = http.client.HTTPConnection("127.0.0.1", port, timeout=0.5)
                try:
                    connection.request("GET", "/")
                    response = connection.getresponse()
                    response.read()
                    if response.status != 200:
                        raise OSError(f"not ready on {port}")
                finally:
                    connection.close()
            return
        except (OSError, http.client.HTTPException) as exc:
            last_error = f"{type(exc).__name__}: {exc}"
            time.sleep(0.025)
    raise RuntimeError(f"readiness deadline on ports {ports}; last probe: {last_error}; "
                       f"network: {network_state()}")


async def read_response(reader, payload):
    head = await reader.readuntil(b"\r\n\r\n")
    status, *header_lines = head.rstrip(b"\r\n").split(b"\r\n")
    headers = {}
    for line in header_lines:
        key, value = line.split(b":", 1)
        headers[key.lower()] = value.strip()
    if status.split()[1] != b"200" or headers.get(b"content-length") != str(len(payload)).encode():
        raise ValueError(f"unexpected response: {status.decode(errors='replace')}")
    body = await reader.readexactly(len(payload))
    if body != payload:
        raise ValueError("upstream response body differs")
    return headers[b"x-backend"].decode("ascii"), headers.get(b"connection", b"").lower() == b"close"


async def load_worker(port, count, payload, ready, start):
    reader = writer = None
    latencies = []
    distribution = Counter()
    try:
        reader, writer = await asyncio.wait_for(asyncio.open_connection("127.0.0.1", port), 5)
        ready.put_nowait(None)
        await start.wait()
        for _ in range(count):
            begin = time.perf_counter_ns()
            async with asyncio.timeout(5):
                if writer is None:
                    reader, writer = await asyncio.open_connection("127.0.0.1", port)
                writer.write(REQUEST)
                await writer.drain()
                backend, close = await read_response(reader, payload)
            latencies.append((time.perf_counter_ns() - begin) / 1_000_000)
            distribution[backend] += 1
            if close:
                writer.close()
                await writer.wait_closed()
                writer = None
        return latencies, distribution
    except (asyncio.IncompleteReadError, asyncio.LimitOverrunError, TimeoutError, KeyError, IndexError) as exc:
        raise ValueError(f"invalid or incomplete response on port {port}: {exc}") from exc
    finally:
        if writer is not None:
            writer.close()
            try:
                await writer.wait_closed()
            except OSError:
                pass


async def run_load(ports, requests, clients, payload_bytes):
    concurrency = min(requests, clients)
    per_worker, remainder = divmod(requests, concurrency)
    ready = asyncio.Queue()
    start = asyncio.Event()
    payload = b"x" * payload_bytes
    tasks = [
        asyncio.create_task(load_worker(ports[index % len(ports)], per_worker + (index < remainder), payload, ready, start))
        for index in range(concurrency)
    ]
    try:
        for _ in tasks:
            await asyncio.wait_for(ready.get(), 6)
        begin = time.perf_counter()
        start.set()
        batches = await asyncio.gather(*tasks)
        elapsed = time.perf_counter() - begin
    finally:
        for task in tasks:
            if not task.done():
                task.cancel()
        await asyncio.gather(*tasks, return_exceptions=True)

    ordered = sorted(value for latencies, _ in batches for value in latencies)
    distribution = Counter()
    for _, counts in batches:
        distribution.update(counts)
    if len(ordered) != requests or distribution.total() != requests:
        raise ValueError(f"completed {len(ordered)} of {requests} requests")

    def percentile(fraction):
        return round(ordered[math.ceil(fraction * requests) - 1], 3)

    return {
        "completed": requests,
        "seconds": round(elapsed, 3),
        "requests_per_second": round(requests / elapsed, 1),
        "p50_ms": percentile(0.50),
        "p95_ms": percentile(0.95),
        "p99_ms": percentile(0.99),
        "backend_counts": dict(distribution),
    }


def binary(path):
    found = shutil.which(path)
    if found is None:
        raise ValueError(f"executable not found: {path}")
    return str(Path(found).resolve())


def version(command):
    result = subprocess.run(command, capture_output=True, text=True, check=True, timeout=5)
    return (result.stdout + result.stderr).strip().splitlines()[0]


def run_benchmark(args):
    with tempfile.TemporaryDirectory(prefix="rustbalancer-compare-") as temp:
        directory = Path(temp)
        downstream, *upstreams = available_ports(4)
        rustbalancer, haproxy, nginx = configurations(directory, downstream, upstreams, args.clients)
        executables = {
            "rustbalancer": (args.rustbalancer, ["--version"], ["--config", str(rustbalancer), "run-http"]),
            "haproxy": (args.haproxy, ["-v"], ["-db", "-f", str(haproxy)]),
            "nginx": (args.nginx, ["-v"], ["-p", str(directory) + "/", "-c", str(nginx), "-g", "daemon off; master_process off;"]),
        }
        commands, versions = {}, {}
        for target in args.targets:
            if target in executables:
                path, version_args, run_args = executables[target]
                executable = binary(path)
                commands[target] = [executable, *run_args]
                versions[target] = version([executable, *version_args])
        env = dict(os.environ, TOKIO_WORKER_THREADS="1", RUST_LOG="off")
        runs = []
        fixture = [
            sys.executable, str(ROOT / "tools/http_fixture.py"),
            "--payload-bytes", str(args.payload_bytes), *map(str, upstreams),
        ]
        with running(fixture, directory, "fixture") as backends:
            wait_ready(backends, upstreams)
            for repeat in range(args.repeats):
                offset = repeat % len(args.targets)
                order = args.targets[offset:] + args.targets[:offset]
                for target in order:
                    if target == "direct":
                        asyncio.run(run_load(upstreams, args.warmup, args.clients, args.payload_bytes))
                        result = asyncio.run(run_load(upstreams, args.requests, args.clients, args.payload_bytes))
                    else:
                        with running(commands[target], directory, target, env) as process:
                            wait_ready(process, [downstream])
                            asyncio.run(run_load([downstream], args.warmup, args.clients, args.payload_bytes))
                            result = asyncio.run(run_load([downstream], args.requests, args.clients, args.payload_bytes))
                    if target != "direct" and set(result["backend_counts"]) != set(map(str, upstreams)):
                        raise RuntimeError(f"{target} did not reach all three upstreams: {result['backend_counts']}")
                    run = {"target": target, "repeat": repeat + 1, **result}
                    runs.append(run)
                    print(json.dumps(run), flush=True)
        summary = {}
        for target in args.targets:
            selected = [run for run in runs if run["target"] == target]
            summary[target] = {
                key: statistics.median(run[key] for run in selected)
                for key in ("requests_per_second", "p50_ms", "p95_ms", "p99_ms")
            }
        report = {
            "system": platform.platform(),
            "python": platform.python_version(),
            "compiler": args.compiler,
            "versions": versions,
            "workload": {key: getattr(args, key) for key in ("targets", "requests", "clients", "repeats", "warmup", "payload_bytes")},
            "runs": runs,
            "median_of_runs": summary,
        }
        if args.output:
            args.output.write_text(json.dumps(report, indent=2) + "\n", encoding="utf-8")
        print(json.dumps(summary, indent=2))


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--targets", nargs="+", choices=TARGETS, default=list(TARGETS))
    parser.add_argument("--rustbalancer", default=str(ROOT / "target/release/load-balancer"))
    parser.add_argument("--haproxy", default="haproxy")
    parser.add_argument("--nginx", default="nginx")
    parser.add_argument("--requests", type=int, default=10000)
    parser.add_argument("--clients", type=int, default=32)
    parser.add_argument("--repeats", type=int, default=3)
    parser.add_argument("--warmup", type=int, default=1000)
    parser.add_argument("--payload-bytes", type=int, choices=(1024, 16384, 65536), default=1024)
    parser.add_argument("--compiler", help="Optional build metadata for the RustBalancer binary")
    parser.add_argument("--output", type=Path)
    args = parser.parse_args()
    if len(set(args.targets)) != len(args.targets):
        parser.error("list each target once")
    if not 3 <= args.requests <= 1_000_000 or not 1 <= args.clients <= 1024:
        parser.error("requests must be in 3..1000000 and clients must be in 1..1024")
    if not 1 <= args.repeats <= 10 or not 1 <= args.warmup <= 100_000:
        parser.error("repeats must be in 1..10 and warmup must be in 1..100000")
    try:
        run_benchmark(args)
    except (RuntimeError, ValueError, OSError, subprocess.SubprocessError) as exc:
        parser.exit(1, f"comparison failed: {exc}\n")


if __name__ == "__main__":
    main()
