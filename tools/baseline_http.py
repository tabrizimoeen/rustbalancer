"""Sequential HTTP/1.1 baseline matrix; raw output must be outside the checkout."""

import argparse
from datetime import datetime, timezone
import hashlib
import json
import os
from pathlib import Path
import platform
import statistics
import subprocess
import sys

from compare_http import ROOT, binary


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--rustbalancer", required=True)
    parser.add_argument("--output", type=Path, required=True)
    parser.add_argument("--seconds", type=int, default=30)
    parser.add_argument("--repeats", type=int, default=3)
    parser.add_argument("--smoke", action="store_true")
    args = parser.parse_args()
    if not 1 <= args.seconds <= 3600 or not 3 <= args.repeats <= 10:
        parser.error("seconds must be 1..3600 and repeats 3..10")
    output = args.output.resolve()
    if output.is_relative_to(ROOT.resolve()):
        parser.error("output must be outside the checkout (artifact retention policy)")
    executable = binary(args.rustbalancer)
    output.mkdir(parents=True, exist_ok=False)
    cases = [("base", 1, 1024, 16, 3), ("workers2", 2, 1024, 16, 3),
             ("workers4", 4, 1024, 16, 3), ("body16k", 1, 16384, 16, 3),
             ("body64k", 1, 65536, 16, 3), ("clients1", 1, 1024, 1, 3),
             ("clients64", 1, 1024, 64, 3), ("backends1", 1, 1024, 16, 1),
             ("backends8", 1, 1024, 16, 8)]
    def git(*command):
        return subprocess.check_output(["git", *command], cwd=ROOT)
    cpuinfo = Path("/proc/cpuinfo")
    report = {"started_at_utc": datetime.now(timezone.utc).isoformat(),
              "commit": git("rev-parse", "HEAD").decode().strip(),
              "dirty_paths": git("status", "--porcelain").decode().splitlines(),
              "working_diff_sha256": hashlib.sha256(git("diff", "HEAD", "--")).hexdigest(),
              "system": platform.platform(), "logical_cpus": os.cpu_count(),
              "cpu_model": next((line.split(":", 1)[1].strip() for line in
                                 cpuinfo.read_text().splitlines() if line.startswith("model name")), None)
                           if cpuinfo.exists() else None,
              "smoke_only": args.smoke, "runs": [], "passed": False,
              "limitations": ["Shared host; client and fixture CPU are not proxy CPU.",
                              "HTTP/1.1 keep-alive only; no allocation profile or instrumentation comparison.",
                              "No automatic detection of host suspend; inspect external power events."]}
    def save():
        (output / "matrix.json").write_text(json.dumps(report, indent=2) + "\n")
    save()
    try:
        for repeat in range(1 if args.smoke else args.repeats):
            for name, workers, payload, clients, backends in cases[repeat:] + cases[:repeat]:
                path = output / f"{name}-{repeat + 1}.json"
                command = [sys.executable, str(ROOT / "tools/endurance_http.py"),
                           "--mode", "load", "--rustbalancer", executable,
                           "--workers", str(workers), "--backends", str(backends),
                           "--payload-bytes", str(payload), "--clients", str(clients),
                           "--max-in-flight", "128", "--load-seconds", str(1 if args.smoke else args.seconds),
                           "--sample-seconds", "1", "--output", str(path)]
                with path.with_suffix(".log").open("w") as log:
                    result = subprocess.run(command, cwd=ROOT, stdout=log, stderr=subprocess.STDOUT,
                                            timeout=(1 if args.smoke else args.seconds) + 60)
                item = {"case": name, "repeat": repeat + 1, "command": command,
                        "exit_code": result.returncode, "raw": path.name}
                if path.exists():
                    raw = json.loads(path.read_text())
                    load = next((p for p in raw["phases"] if p["name"] == "load"), None)
                    if load:
                        item["load"] = {key: load[key] for key in
                                        ("requests_per_second", "p95_ms", "p99_ms", "errors",
                                         "censored_at_deadline", "seconds")}
                    if not raw.get("passed"):
                        item["exit_code"] = result.returncode or 1
                report["runs"].append(item)
                save()
                print(f"{name} repeat={repeat + 1} exit={result.returncode}", flush=True)
                if item["exit_code"]:
                    raise RuntimeError(f"Failed run: {path}")
        report["summary"] = {}
        for name, *_ in cases:
            loads = [r["load"] for r in report["runs"] if r["case"] == name]
            report["summary"][name] = {
                metric: {"median": statistics.median(values), "min": min(values), "max": max(values)}
                for metric in ("requests_per_second", "p95_ms", "p99_ms")
                for values in [[load[metric] for load in loads]]}
        report["passed"] = True
    except (Exception, KeyboardInterrupt) as exc:
        report["error"] = f"{type(exc).__name__}: {exc}"
    finally:
        save()
    return 0 if report["passed"] else 1


if __name__ == "__main__":
    sys.exit(main())
