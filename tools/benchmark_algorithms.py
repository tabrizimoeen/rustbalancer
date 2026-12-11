"""Compare all six TCP balancing algorithms with new connections per request."""

import argparse
import asyncio
import json
import os
from pathlib import Path
import platform
import signal
import statistics
import subprocess
import sys
import tempfile

from compare_http import ROOT, available_ports, binary, running, wait_ready, version
from endurance_http import interrupted, metadata, phase

ALGORITHMS = ("round_robin", "smooth_weighted_round_robin", "least_connections",
              "weighted_least_connections", "ip_hash", "consistent_hash")


def run(args):
    executable = binary(args.rustbalancer)
    args.output.parent.mkdir(parents=True, exist_ok=True)
    source_ips = [f"127.0.0.{index + 2}" for index in range(args.source_ips)]
    report = {**metadata(executable), "system": platform.platform(), "python": platform.python_version(),
              "compiler": version(["rustc", "--version"]),
              "binary": executable, "version": version([executable, "--version"]),
              "settings": {key: str(value) if isinstance(value, Path) else value for key, value in vars(args).items()},
              "workload": "one validated 1KiB HTTP response per new TCP connection; latency includes connect",
              "source_ips": source_ips, "runs": [], "passed": False}
    failures = []
    try:
        logs = args.output.parent / f"{args.output.stem}-logs"
        logs.mkdir(exist_ok=True)
        report["logs_directory"] = str(logs)
        with tempfile.TemporaryDirectory(prefix="rustbalancer-algorithms-") as temp:
            directory = Path(temp)
            port, *upstreams = available_ports(args.backends + 1)
            backend_names = {str(value): f"backend-{index + 1}" for index, value in enumerate(upstreams)}
            fixture_command = [sys.executable, str(ROOT / "tools/http_fixture.py"), *map(str, upstreams)]
            env = dict(os.environ, TOKIO_WORKER_THREADS="1", RUST_LOG="off")
            with running(fixture_command, logs, "fixture") as fixture:
                wait_ready(fixture, upstreams)
                for repeat in range(args.repeats):
                    order = args.algorithms[repeat % len(args.algorithms):] + args.algorithms[:repeat % len(args.algorithms)]
                    for algorithm in order:
                        config = directory / "proxy.toml"
                        config.write_text(
                            f"[tcp]\nlisten = '127.0.0.1:{port}'\nalgorithm = '{algorithm}'\n"
                            "max_connections = 1024\nsession_timeout_ms = 30000\ndrain_timeout_ms = 1000\n"
                            + "".join(f"[[backends]]\nname = 'backend-{index + 1}'\naddress = '127.0.0.1:{value}'\nweight = {args.weights[index % len(args.weights)]}\n"
                                      for index, value in enumerate(upstreams)), encoding="utf-8")
                        subprocess.run([executable, "--config", str(config), "check"], check=True, capture_output=True, timeout=10)
                        with running([executable, "--config", str(config), "run"], logs,
                                     f"repeat-{repeat + 1}-{algorithm}", env) as process:
                            wait_ready(process, [port])
                            for name, seconds in [("warmup", args.warmup_seconds), (algorithm, args.seconds)]:
                                result = asyncio.run(phase(
                                    port, args.clients, seconds, seconds, b"x" * 1024, set(backend_names),
                                    process, fixture, name, lambda sample: None,
                                    fresh_connections=True, source_ips=source_ips))
                                if result["errors"] or result["completed"] == 0:
                                    failures.append(f"{algorithm} repeat {repeat + 1} {name}: {result['errors']}")
                                if name == "warmup":
                                    warmup = result
                        # Hash algorithms deliberately preserve affinity; full coverage is not a gate.
                        result["backend_counts"] = {backend_names[key]: count for key, count in result["backend_counts"].items()}
                        result.update(algorithm=algorithm, repeat=repeat + 1)
                        result["warmup"] = warmup
                        report["runs"].append(result)
                        print(json.dumps({key: value for key, value in result.items() if key not in ("samples", "warmup")}), flush=True)
                        args.output.write_text(json.dumps(report, indent=2) + "\n", encoding="utf-8")
            report["median_of_runs"] = {
                algorithm: {key: statistics.median(result[key] for result in report["runs"] if result["algorithm"] == algorithm)
                            for key in ("requests_per_second", "p50_ms", "p95_ms", "p99_ms")}
                for algorithm in args.algorithms
                if all(result["completed"] for result in report["runs"] if result["algorithm"] == algorithm)
            }
            report["failures"] = failures
            report["passed"] = not failures
    except (Exception, KeyboardInterrupt) as exc:
        report["fatal_error"] = f"{type(exc).__name__}: {exc}"
    finally:
        args.output.write_text(json.dumps(report, indent=2) + "\n", encoding="utf-8")
    print(json.dumps({"passed": report["passed"], "output": str(args.output), "failures": failures, "fatal_error": report.get("fatal_error")}))
    return 0 if report["passed"] else 1


def main():
    signal.signal(signal.SIGTERM, interrupted)
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--rustbalancer", default=str(ROOT / "target/release/load-balancer"))
    parser.add_argument("--backends", type=int, choices=[3, 32, 256], default=3)
    parser.add_argument("--algorithms", nargs="+", choices=ALGORITHMS, default=list(ALGORITHMS))
    parser.add_argument("--clients", type=int, default=32)
    parser.add_argument("--source-ips", type=int, default=32)
    parser.add_argument("--seconds", type=int, default=20)
    parser.add_argument("--warmup-seconds", type=int, default=3)
    parser.add_argument("--repeats", type=int, default=3)
    parser.add_argument("--weights", type=int, nargs=3, default=[1, 1, 1])
    parser.add_argument("--output", type=Path, default=ROOT / "benches/results/algorithms.json")
    args = parser.parse_args()
    if not 1 <= args.clients <= 512 or not 1 <= args.source_ips <= min(args.clients, 253):
        parser.error("clients must be in 1..512 and source-ips in 1..min(clients,253)")
    if not 1 <= args.repeats <= 10 or not 1 <= args.seconds <= 3600 or not 1 <= args.warmup_seconds <= 60:
        parser.error("repeats must be in 1..10, seconds in 1..3600, warmup-seconds in 1..60")
    if not all(1 <= weight <= 1000 for weight in args.weights):
        parser.error("weights must be in 1..1000")
    return run(args)


if __name__ == "__main__":
    sys.exit(main())
