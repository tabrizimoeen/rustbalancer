"""Local HTTP/1.1 load, stress/recovery and soak tests (Python 3.11+)."""

import argparse
import asyncio
from collections import Counter
from datetime import datetime, timezone
import hashlib
import json
import math
import os
from pathlib import Path
import platform
import signal
import subprocess
import sys
import tempfile
import time

from compare_http import ROOT, REQUEST, available_ports, binary, network_state, running, wait_ready, version


def metadata(executable, workers=1):
    with open(executable, "rb") as stream:
        digest = hashlib.file_digest(stream, "sha256").hexdigest()
    return {"started_at_utc": datetime.now(timezone.utc).isoformat(),
            "binary_sha256": digest, "logical_cpus": os.cpu_count(),
            "tokio_worker_threads": workers, "rust_log": "off", "network": network_state(),
            "isolated_network": os.environ.get("RUSTBALANCER_ISOLATED_NETWORK") == "1"}


class Window:
    """Fixed-resolution, bounded histogram; never retain individual requests."""

    def __init__(self):
        self.success = 0
        self.errors = Counter()
        self.backends = Counter()
        self.histogram = Counter()

    def record(self, elapsed, backend=None, error=None):
        if error is not None:
            self.errors[error] += 1
        else:
            self.success += 1
            self.backends[backend] += 1
            self.histogram[min(100000, max(1, math.ceil(elapsed * 10000)))] += 1

    def report(self, seconds):
        def percentile(fraction):
            rank = math.ceil(self.success * fraction)
            count = 0
            for bucket, frequency in sorted(self.histogram.items()):
                count += frequency
                if count >= rank:
                    return bucket / 10
            return None

        attempts = self.success + self.errors.total()
        return {
            "completed": self.success, "errors": dict(self.errors), "attempts": attempts,
            "error_rate": self.errors.total() / attempts if attempts else None,
            "seconds": round(seconds, 3),
            "requests_per_second": round(self.success / seconds, 1),
            "p50_ms": percentile(.50), "p95_ms": percentile(.95), "p99_ms": percentile(.99),
            "backend_counts": dict(self.backends),
        }


async def response(reader, payload, backends):
    head = await reader.readuntil(b"\r\n\r\n")
    status, *lines = head.rstrip(b"\r\n").split(b"\r\n")
    code = int(status.split()[1])
    if not 100 <= code <= 599:
        raise ValueError("unexpected status")
    if code != 200:
        return None, f"http_{code}", True
    headers = dict(line.lower().split(b":", 1) for line in lines)
    headers = {key: value.strip() for key, value in headers.items()}
    if headers.get(b"content-length") != str(len(payload)).encode():
        raise ValueError("unexpected length")
    if await reader.readexactly(len(payload)) != payload:
        raise ValueError("unexpected body")
    backend = headers.get(b"x-backend", b"").decode("ascii")
    if backend not in backends:
        raise ValueError("unexpected backend")
    return backend, None, headers.get(b"connection", b"").lower() == b"close"


async def close(writer):
    if writer is not None:
        writer.close()
        try:
            await asyncio.wait_for(writer.wait_closed(), .5)
        except (OSError, TimeoutError):
            pass


def resources(pid):
    """Linux process samples; explicitly unavailable on other platforms."""
    try:
        status = Path(f"/proc/{pid}/status").read_text()
        rss = next(int(line.split()[1]) for line in status.splitlines() if line.startswith("VmRSS:"))
        # Fields after the final ')' avoid spaces and parentheses in comm.
        fields = Path(f"/proc/{pid}/stat").read_text().rsplit(")", 1)[1].split()
        cpu = (int(fields[11]) + int(fields[12])) / os.sysconf("SC_CLK_TCK")
        return {"rss_kib": rss, "file_descriptors": len(list(Path(f"/proc/{pid}/fd").iterdir())),
                "cpu_seconds": cpu}
    except (OSError, StopIteration):
        return {"rss_kib": None, "file_descriptors": None, "cpu_seconds": None}


async def phase(port, clients, duration, interval, payload, backends, process, fixture, name, emit,
                fresh_connections=False, source_ips=None):
    total = Window()
    window = Window()
    begin = time.monotonic()
    deadline = begin + duration

    async def worker(index):
        reader = writer = None
        try:
            while time.monotonic() < deadline:
                started = time.monotonic()
                error = backend = None
                closing = False
                try:
                    async with asyncio.timeout(min(5, max(.001, deadline - started))):
                        if writer is None:
                            local = (source_ips[index % len(source_ips)], 0) if source_ips else None
                            reader, writer = await asyncio.open_connection("127.0.0.1", port, limit=16384, local_addr=local)
                        writer.write(REQUEST if not fresh_connections else
                                     b"GET / HTTP/1.1\r\nHost: localhost\r\nConnection: close\r\n\r\n")
                        await writer.drain()
                        backend, error, closing = await response(reader, payload, backends)
                except TimeoutError:
                    # The end of the phase censors unfinished requests, not a server error.
                    error = "phase_deadline" if time.monotonic() >= deadline else "timeout"
                except (OSError, asyncio.IncompleteReadError):
                    error = "connection"
                except (ValueError, KeyError, IndexError, asyncio.LimitOverrunError):
                    error = "invalid_response"
                elapsed = time.monotonic() - started
                if error == "phase_deadline" or time.monotonic() >= deadline:
                    censored[0] += 1
                    break
                total.record(elapsed, backend, error)
                window.record(elapsed, backend, error)
                if error or closing or fresh_connections:
                    await close(writer)
                    writer = None
                if error:
                    await asyncio.sleep(.01)
        finally:
            await close(writer)

    censored = [0]
    tasks = [asyncio.create_task(worker(index)) for index in range(clients)]
    samples = []
    last = begin
    try:
        while time.monotonic() < deadline:
            await asyncio.sleep(min(interval, max(0, deadline - time.monotonic())))
            now = time.monotonic()
            if process.poll() is not None or fixture.poll() is not None:
                raise RuntimeError("proxy or fixture exited during workload")
            for task in tasks:
                if task.done() and task.exception() is not None:
                    raise task.exception()
            sample = {"phase": name, "elapsed_seconds": round(now - begin, 3),
                      **window.report(now - last), **resources(process.pid), **network_state()}
            samples.append(sample)
            emit(sample)
            window = Window()
            last = now
        measurement_end = time.monotonic()
        await asyncio.gather(*tasks)
    finally:
        for task in tasks:
            if not task.done():
                task.cancel()
        await asyncio.gather(*tasks, return_exceptions=True)
    return {"name": name, "clients": clients, "requested_seconds": duration,
            "censored_at_deadline": censored[0],
            "cleanup_seconds": round(time.monotonic() - measurement_end, 3),
            **total.report(measurement_end - begin),
            "samples": samples}


def evaluate(phases, backends, max_error_rate, max_p99_ms):
    failures = []
    for result in phases:
        name = result["name"]
        if result["completed"] == 0:
            failures.append(f"{name}: no successful responses")
        if set(result["backend_counts"]) != backends:
            failures.append(f"{name}: did not reach every backend")
        if result["errors"].get("invalid_response", 0):
            failures.append(f"{name}: invalid responses")
        if name.startswith("stress-"):
            continue  # Overload errors are measured; recovery must meet normal gates.
        for sample in [result, *result["samples"]]:
            if sample["error_rate"] is None or sample["error_rate"] > max_error_rate:
                failures.append(f"{name}: error-rate gate failed")
                break
            if sample["p99_ms"] is None or sample["p99_ms"] > max_p99_ms:
                failures.append(f"{name}: p99 gate failed")
                break
    return failures


def run(args):
    executable = binary(args.rustbalancer)
    args.output.parent.mkdir(parents=True, exist_ok=True)
    timeline = args.output.with_suffix(".jsonl")
    report = {**metadata(executable, args.workers), "system": platform.platform(), "python": platform.python_version(),
              "binary": executable, "version": version([executable, "--version"]),
              "compiler": version(["rustc", "--version"]),
              "settings": {key: str(value) if isinstance(value, Path) else value for key, value in vars(args).items()},
              "latency": "successful requests only; 0.1ms upper-bound buckets; capped at 10000ms",
              "phases": [], "passed": False}
    try:
        with tempfile.TemporaryDirectory(prefix="rustbalancer-endurance-") as temp, timeline.open("w", encoding="utf-8") as stream:
            directory = Path(temp)
            port, *upstreams = available_ports(args.backends + 1)
            config = directory / "proxy.toml"
            config.write_text(
                f"[http]\nlisten = '127.0.0.1:{port}'\nmax_connections = 1024\n"
                f"max_in_flight = {args.max_in_flight}\n"
                '[[routes]]\npath_prefix = "/"\nprotocol = "http1"\n'
                f"upstreams = {json.dumps([f'127.0.0.1:{p}' for p in upstreams])}\n", encoding="utf-8")
            subprocess.run([executable, "--config", str(config), "check-http"], check=True, capture_output=True, timeout=10)
            fixture_command = [sys.executable, str(ROOT / "tools/http_fixture.py"), "--payload-bytes", str(args.payload_bytes), *map(str, upstreams)]
            env = dict(os.environ, TOKIO_WORKER_THREADS=str(args.workers), RUST_LOG="off")
            with running(fixture_command, directory, "fixture") as fixture:
                wait_ready(fixture, upstreams)
                with running([executable, "--config", str(config), "run-http"], directory, "proxy", env) as process:
                    wait_ready(process, [port])
                    report["pid"] = process.pid
                    report["initial_resources"] = resources(process.pid)
                    backends = set(map(str, upstreams))

                    def emit(sample):
                        line = json.dumps(sample)
                        stream.write(line + "\n")
                        stream.flush()
                        print(line, flush=True)

                    plan = [("warmup", args.clients, 5)]
                    if args.mode in ("all", "load"):
                        plan.append(("load", args.clients, args.load_seconds))
                    if args.mode in ("all", "stress"):
                        plan.extend((f"stress-{clients}", clients, args.stress_seconds) for clients in args.stress_clients)
                        plan.append(("recovery", args.clients, args.load_seconds))
                    if args.mode in ("all", "soak"):
                        plan.append(("soak", args.clients, args.soak_seconds))
                    for name, clients, seconds in plan:
                        result = asyncio.run(phase(port, clients, seconds, args.sample_seconds,
                                                  b"x" * args.payload_bytes, backends, process, fixture, name, emit))
                        report["phases"].append(result)
                        args.output.write_text(json.dumps(report, indent=2) + "\n", encoding="utf-8")
                    report["final_resources"] = resources(process.pid)
                    report["failures"] = evaluate(report["phases"], backends, args.max_error_rate, args.max_p99_ms)
                    report["passed"] = not report["failures"]
    except (Exception, KeyboardInterrupt) as exc:
        report["fatal_error"] = f"{type(exc).__name__}: {exc}"
    finally:
        args.output.write_text(json.dumps(report, indent=2) + "\n", encoding="utf-8")
    print(json.dumps({"passed": report["passed"], "output": str(args.output), "failures": report.get("failures"), "fatal_error": report.get("fatal_error")}))
    return 0 if report["passed"] else 1


def main():
    signal.signal(signal.SIGTERM, interrupted)
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--mode", choices=("all", "load", "stress", "soak"), default="all")
    parser.add_argument("--rustbalancer", default=str(ROOT / "target/release/load-balancer"))
    parser.add_argument("--clients", type=int, default=16)
    parser.add_argument("--workers", type=int, choices=range(1, 65), default=1)
    parser.add_argument("--backends", type=int, choices=range(1, 65), default=3)
    parser.add_argument("--max-in-flight", type=int, default=32)
    parser.add_argument("--stress-clients", type=int, nargs="+", default=[16, 32, 64, 128, 256])
    parser.add_argument("--load-seconds", type=int, default=60)
    parser.add_argument("--stress-seconds", type=int, default=30)
    parser.add_argument("--soak-seconds", type=int, default=1800)
    parser.add_argument("--sample-seconds", type=int, default=30)
    parser.add_argument("--payload-bytes", type=int, choices=(1024, 16384, 65536), default=1024)
    parser.add_argument("--max-error-rate", type=float, default=0)
    parser.add_argument("--max-p99-ms", type=float, default=1000)
    parser.add_argument("--output", type=Path, default=ROOT / "benches/results/endurance.json")
    args = parser.parse_args()
    if not all(1 <= clients <= 512 for clients in [args.clients, *args.stress_clients]):
        parser.error("clients must be in 1..512")
    if not 1 <= args.max_in_flight <= 1024:
        parser.error("max-in-flight must be in 1..1024")
    if not all(1 <= seconds <= 86400 for seconds in [args.load_seconds, args.stress_seconds, args.soak_seconds]):
        parser.error("phase durations must be in 1..86400 seconds")
    if not 1 <= args.sample_seconds <= 3600:
        parser.error("sample-seconds must be in 1..3600")
    if not 0 <= args.max_error_rate < 1 or not 0 < args.max_p99_ms <= 10000:
        parser.error("invalid error-rate or p99 gate")
    return run(args)


def interrupted(signum, frame):
    raise KeyboardInterrupt(f"signal {signum}")


if __name__ == "__main__":
    sys.exit(main())
