"""Separate TCP Callgrind/DHAT profiles; never interpret profiled RPS as capacity."""

import argparse
from datetime import datetime, timezone
import hashlib
import json
import os
import signal
from pathlib import Path
import subprocess
import sys
import tempfile

from compare_http import ROOT, available_ports, binary, running, wait_ready, version
from protocol_baseline import bounded_files, histogram, probe, summary
from endurance_http import interrupted


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--rustbalancer", required=True)
    parser.add_argument("--output", type=Path, required=True)
    parser.add_argument("--requests", type=int, default=1000)
    parser.add_argument("--tools", nargs="+", choices=["callgrind", "dhat"], default=["callgrind", "dhat"])
    parser.add_argument("--pool-size", type=int, choices=[3, 32, 256], default=3)
    parser.add_argument("--algorithms", nargs="+", choices=["least_connections", "weighted_least_connections", "consistent_hash"], default=["least_connections", "consistent_hash"])
    args = parser.parse_args()
    if sys.platform != "linux" or not 200 <= args.requests <= 10000:
        parser.error("Linux/WSL required; requests must be 200..10000")
    signal.signal(signal.SIGTERM, interrupted)
    executable = binary(args.rustbalancer)
    for required in ["valgrind", "h2load", "curl"]:
        try:
            binary(required)
        except ValueError as exc:
            parser.error(str(exc))
    output = args.output.resolve()
    if output.is_relative_to(ROOT.resolve()):
        parser.error("output must be outside checkout")
    output.mkdir(parents=True, exist_ok=False)
    report = {"started_at_utc": datetime.now(timezone.utc).isoformat(), "passed": False, "runs": [],
              "commit": subprocess.check_output(["git", "rev-parse", "HEAD"], cwd=ROOT, text=True).strip(),
              "binary_sha256": hashlib.sha256(Path(executable).read_bytes()).hexdigest(),
              "valgrind": version(["valgrind", "--version"]), "pool_size": args.pool_size,
              "limitations": ["Profiles include startup, readiness and shutdown; profiled throughput is not native capacity.",
                              "Payload is checked by preflight; bulk load checks HTTP completion/status.",
                              "Equal weights and one source IP; not a distribution/fairness measurement."]}
    def save():
        (output / "results.json").write_text(json.dumps(report, indent=2) + "\n")
    save()
    try:
        for algorithm in args.algorithms:
            plan = ([("callgrind", args.requests)] if "callgrind" in args.tools else []) + ([("dhat", 100), ("dhat", args.requests)] if "dhat" in args.tools else [])
            for tool, count in plan:
                name = f"{algorithm}-{tool}-{count}"
                with tempfile.TemporaryDirectory() as temp:
                    directory = Path(temp)
                    port, *upstreams = available_ports(args.pool_size + 1)
                    config = f"[tcp]\nlisten='127.0.0.1:{port}'\nalgorithm='{algorithm}'\nmax_connections=128\n"
                    config += "".join(f"[[backends]]\nname='backend-{index}'\naddress='127.0.0.1:{address}'\n" for index, address in enumerate(upstreams))
                    path = directory / "proxy.toml"; path.write_text(config)
                    profile = output / (name + ".out")
                    option = "callgrind-out-file" if tool == "callgrind" else "dhat-out-file"
                    command = ["valgrind", f"--tool={tool}", f"--{option}={profile}", "--num-callers=30", executable, "--config", str(path), "run"]
                    fixture = [sys.executable, str(ROOT / "tools/http_fixture.py"), *map(str, upstreams)]
                    env = dict(os.environ, TOKIO_WORKER_THREADS="1", RUST_LOG="off")
                    with running(fixture, output, name + "-fixture") as backend:
                        wait_ready(backend, upstreams)
                        with running(command, output, name + "-proxy", env, bounded_files) as process:
                            probe(process, f"http://127.0.0.1:{port}/", "http1", directory)
                            log_path = output / (name + ".tsv")
                            client = ["h2load", "--h1", "-t1", "-c16", "-m1", "-H", "Connection: close", "-n", str(count), f"--log-file={log_path}", f"http://127.0.0.1:{port}/"]
                            with (output / (name + ".log")).open("w") as log:
                                result = subprocess.run(client, stdout=log, stderr=subprocess.STDOUT, timeout=180, preexec_fn=bounded_files)
                            measured = summary((output / (name + ".log")).read_text())
                            logged = histogram(log_path); log_path.unlink()
                            if result.returncode or measured["succeeded"] != count or logged["completed"] != count or logged["logged_errors"]:
                                raise RuntimeError("TCP profile workload failed")
                    item = {"algorithm": algorithm, "tool": tool, "requests": count, "command": command,
                            "client_command": client, "request_connection_header": "close", "completed": measured["succeeded"]}
                    if tool == "dhat":
                        data = json.loads(profile.read_text())
                        item["total_bytes"] = sum(p["tb"] for p in data["pps"])
                        item["total_blocks"] = sum(p["tbk"] for p in data["pps"])
                    else:
                        with profile.open() as stream:
                            if not any(line.startswith("summary:") for line in stream):
                                raise ValueError("incomplete callgrind profile")
                    report["runs"].append(item); save()
                    print(name, "PASS", flush=True)
        report["passed"] = True
    except (Exception, KeyboardInterrupt) as exc:
        report["error"] = f"{type(exc).__name__}: {exc}"
    finally:
        save()
    return 0 if report["passed"] else 1


if __name__ == "__main__":
    sys.exit(main())
