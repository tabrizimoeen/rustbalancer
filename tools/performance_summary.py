"""Render saved performance JSON as a small text table, without rerunning tests."""

import argparse
import json
from pathlib import Path


def render(directory):
    lines = ["RustBalancer performance results", ""]
    endurance = directory / "endurance.json"
    algorithms = directory / "algorithms.json"
    if endurance.exists():
        report = json.loads(endurance.read_text(encoding="utf-8"))
        lines += [f"HTTP suite: {'PASS' if report['passed'] else 'FAIL / INCOMPLETE'}", report["system"],
                  "Phase             Seconds    Success       Errors       RPS    p95 ms    p99 ms"]
        for result in report["phases"]:
            lines.append(f"{result['name']:<17} {result['seconds']:>7.1f} {result['completed']:>10} "
                         f"{sum(result['errors'].values()):>10} {result['requests_per_second']:>9.1f} "
                         f"{str(result['p95_ms']):>9} {str(result['p99_ms']):>9}")
            if result["name"] == "soak" and result["samples"]:
                first, last = result["samples"][0], result["samples"][-1]
                lines.append(f"  Soak RSS KiB first/last: {first['rss_kib']} / {last['rss_kib']}; "
                             f"FD first/last: {first['file_descriptors']} / {last['file_descriptors']}")
        lines.extend(report.get("failures", []))
        if report.get("fatal_error"):
            lines.append(report["fatal_error"])
        lines.append("")
    if algorithms.exists():
        report = json.loads(algorithms.read_text(encoding="utf-8"))
        lines += [f"TCP algorithms: {'PASS' if report['passed'] else 'FAIL / INCOMPLETE'}", report["system"],
                  "Algorithm                         Median conn/s    p95 ms    p99 ms"]
        for name, result in report.get("median_of_runs", {}).items():
            lines.append(f"{name:<33} {result['requests_per_second']:>13.1f} "
                         f"{result['p95_ms']:>9.1f} {result['p99_ms']:>9.1f}")
        lines.extend(report.get("failures", []))
        if report.get("fatal_error"):
            lines.append(report["fatal_error"])
    lines += ["", "Shared-host loopback measurements; not production capacity or an algorithm ranking.",
              "Inspect raw JSON for settings, repetitions, backend counts and deadline-censored requests."]
    return "\n".join(lines) + "\n"


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("directory", type=Path)
    args = parser.parse_args()
    print(render(args.directory), end="")
