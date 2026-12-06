"""One-command local performance suite. Builds release and saves dated reports."""

import argparse
from datetime import datetime, timezone
import json
import os
from pathlib import Path
import shutil
import subprocess
import sys

from performance_summary import render

ROOT = Path(__file__).resolve().parents[1]


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--suite", choices=("all", "load", "stress", "soak", "algorithms"), default="all")
    parser.add_argument("--soak-minutes", type=int, default=30)
    parser.add_argument("--clients", type=int, default=16, help="HTTP clients; algorithm benchmark defaults to 32")
    parser.add_argument("--algorithm-clients", type=int, default=32)
    parser.add_argument("--repeats", type=int, default=3)
    parser.add_argument("--algorithm-seconds", type=int, default=20)
    parser.add_argument("--weights", type=int, nargs=3, default=[1, 1, 1])
    parser.add_argument("--skip-build", action="store_true", help="Use an existing release binary")
    parser.add_argument("--verify", action="store_true", help="Also run fmt, check, strict Clippy and Rust tests")
    parser.add_argument("--smoke", action="store_true", help="Short harness check; not a soak or capacity result")
    parser.add_argument("--output-dir", type=Path, help="New directory; defaults to a UTC timestamp under benches/results")
    args = parser.parse_args()
    if not 1 <= args.soak_minutes <= 1440 or not 1 <= args.repeats <= 10:
        parser.error("soak-minutes must be in 1..1440, repeats in 1..10")
    if not all(1 <= count <= 512 for count in (args.clients, args.algorithm_clients)):
        parser.error("client counts must be in 1..512")
    if not 1 <= args.algorithm_seconds <= 3600 or not all(1 <= weight <= 1000 for weight in args.weights):
        parser.error("algorithm-seconds must be in 1..3600 and weights in 1..1000")
    # WSL's non-login entry point may omit rustup's bin directory.
    cargo_bin = Path.home() / ".cargo/bin"
    if shutil.which("cargo") is None and cargo_bin.is_dir():
        os.environ["PATH"] = str(cargo_bin) + os.pathsep + os.environ.get("PATH", "")
    output = args.output_dir or ROOT / "benches/results" / datetime.now(timezone.utc).strftime("%Y%m%d-%H%M%S-%fZ")
    output = output.resolve()
    output.mkdir(parents=True, exist_ok=False)
    print(f"Reports: {output}", flush=True)
    commands = []
    if args.verify:
        commands.extend([
            ("fmt", ["cargo", "fmt", "--all", "--", "--check"]),
            ("check", ["cargo", "check", "--locked", "--workspace", "--all-targets"]),
            ("clippy", ["cargo", "clippy", "--locked", "--workspace", "--all-targets", "--all-features", "--", "-D", "warnings"]),
            ("test", ["cargo", "test", "--locked", "--workspace", "--all-features"]),
        ])
    if not args.skip_build:
        commands.append(("build", ["cargo", "build", "--locked", "--workspace", "--release"]))
    if args.suite != "algorithms":
        command = [sys.executable, str(ROOT / "tools/endurance_http.py"), "--mode", args.suite,
                   "--clients", str(args.clients), "--soak-seconds", str(args.soak_minutes * 60),
                   "--output", str(output / "endurance.json")]
        if args.smoke:
            command.extend(["--load-seconds", "2", "--stress-seconds", "2", "--soak-seconds", "3", "--sample-seconds", "1"])
        commands.append(("endurance", command))
    if args.suite in ("all", "algorithms"):
        command = [sys.executable, str(ROOT / "tools/benchmark_algorithms.py"), "--clients", str(args.algorithm_clients),
                   "--source-ips", str(min(32, args.algorithm_clients)), "--repeats", str(args.repeats),
                   "--seconds", str(args.algorithm_seconds), "--weights", *map(str, args.weights),
                   "--output", str(output / "algorithms.json")]
        if args.smoke:
            command.extend(["--seconds", "1", "--warmup-seconds", "1", "--repeats", "1"])
        commands.append(("algorithms", command))
    results = []
    try:
        for name, command in commands:
            print(f"Starting {name}; live output and log: {output / (name + '.log')}", flush=True)
            with (output / f"{name}.log").open("w", encoding="utf-8") as log:
                process = subprocess.Popen(command, cwd=ROOT, stdout=subprocess.PIPE, stderr=subprocess.STDOUT, text=True)
                try:
                    for line in process.stdout:
                        print(line, end="", flush=True)
                        log.write(line)
                        log.flush()
                    code = process.wait()
                finally:
                    if process.poll() is None:
                        process.terminate()
                        try:
                            process.wait(timeout=20)
                        except subprocess.TimeoutExpired:
                            process.kill()
                            process.wait()
                    process.stdout.close()
            results.append({"step": name, "command": command, "exit_code": code})
            if code and name not in ("endurance", "algorithms"):
                break
    finally:
        passed = len(results) == len(commands) and all(result["exit_code"] == 0 for result in results)
        (output / "summary.json").write_text(json.dumps({"passed": passed, "smoke_only": args.smoke, "steps": results}, indent=2) + "\n", encoding="utf-8")
        summary = render(output)
        if args.smoke:
            summary = "SMOKE ONLY: short harness verification, not endurance/capacity evidence.\n\n" + summary
        (output / "SUMMARY.txt").write_text(summary, encoding="utf-8")
        print(summary)
    print(f"{'PASS' if passed else 'FAIL'}: {output}")
    return 0 if passed else 1


if __name__ == "__main__":
    sys.exit(main())
