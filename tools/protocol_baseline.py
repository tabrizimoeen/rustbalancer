"""Bounded Linux/WSL HTTP protocol baselines and separate Valgrind profiles."""

import argparse
from contextlib import ExitStack, contextmanager
from datetime import datetime, timezone
import hashlib
import json
import math
import os
from pathlib import Path
import platform
import re
import signal
import statistics
import subprocess
import sys
import tempfile
import time

from compare_http import ROOT, available_ports, binary, network_state, running, version
from endurance_http import interrupted, resources


@contextmanager
def load_child(command, **options):
    # Defer cancellation until the PID is owned; children restore the old mask.
    previous = signal.pthread_sigmask(signal.SIG_BLOCK, {signal.SIGTERM, signal.SIGINT})
    child = None
    setup = options.pop("preexec_fn", None)
    def prepare():
        signal.pthread_sigmask(signal.SIG_SETMASK, previous)
        if setup:
            setup()
    try:
        child = subprocess.Popen(command, preexec_fn=prepare, **options)
        signal.pthread_sigmask(signal.SIG_SETMASK, previous)
        yield child
    finally:
        if child is not None:
            if child.poll() is None:
                child.kill()
            child.wait()
        signal.pthread_sigmask(signal.SIG_SETMASK, previous)


def aggregate(runs):
    """Descriptive per-run medians/ranges, never pooled latency percentiles."""
    if not runs or any(not run["passed"] for run in runs):
        raise ValueError("cannot summarize an empty or failed suite")
    result = {}
    for case in sorted({run["case"] for run in runs}):
        selected = [run for run in runs if run["case"] == case]
        result[case] = {
            metric: {"median": statistics.median(values), "min": min(values), "max": max(values)}
            for metric in ["requests_per_second", "p95_ms", "p99_ms"]
            for values in [[run[metric] for run in selected]]}
        result[case]["completed_total"] = sum(run["succeeded"] for run in selected)
        result[case]["started_minus_done"] = sum(run["started"] - run["done"] for run in selected)
    return result


def histogram(path):
    """Stream bounded h2load TSV into fixed 0.1ms bins (successful responses)."""
    bins = [0] * 100001
    completed = errors = 0
    with path.open() as stream:
        for line in stream:
            fields = line.split()
            if len(fields) < 3:
                raise ValueError("incomplete h2load log row")
            status, micros = int(fields[1]), int(fields[2])
            if micros < 0:
                raise ValueError("negative latency")
            if status != 200:
                errors += 1
                continue
            completed += 1
            bins[min(100000, (micros + 99) // 100)] += 1
    def percentile(fraction):
        count = 0
        for slot, value in enumerate(bins):
            count += value
            if count >= math.ceil(completed * fraction) and completed:
                return slot / 10
        return None
    return {"completed": completed, "logged_errors": errors,
            "p95_ms": percentile(.95), "p99_ms": percentile(.99)}


def summary(text):
    match = re.search(r"requests: (\d+) total, (\d+) started, (\d+) done, (\d+) succeeded, (\d+) failed, (\d+) errored, (\d+) timeout", text)
    if not match:
        raise ValueError("missing h2load request summary")
    keys = ["total", "started", "done", "succeeded", "failed", "errored", "timeout"]
    result = dict(zip(keys, map(int, match.groups())))
    rate = re.search(r"finished in .*?, ([\d.]+) req/s", text)
    if rate is None:
        raise ValueError("missing h2load rate")
    result["requests_per_second"] = float(rate.group(1))
    return result


def bounded_files():
    import resource
    resource.setrlimit(resource.RLIMIT_FSIZE, (128 * 1024 * 1024,) * 2)


def probe(process, uri, protocol, directory, certificate=None):
    flags = ["--http1.1"] if protocol == "http1" else ["--http2" if uri.startswith("https:") else "--http2-prior-knowledge"]
    command = ["curl", "--silent", "--show-error", "--fail", "--max-time", "3", *flags]
    if certificate:
        command += ["--cacert", str(certificate)]
    command += ["--output", str(directory / "probe.body"), "--write-out", "%{http_version}", uri]
    deadline = time.monotonic() + 40
    while time.monotonic() < deadline:
        if process.poll() is not None:
            raise RuntimeError("child exited before readiness")
        result = subprocess.run(command, capture_output=True, timeout=5)
        if result.returncode == 0:
            negotiated = result.stdout.decode().strip()
            if (protocol == "http1" and negotiated != "1.1") or (protocol == "h2" and negotiated != "2"):
                raise ValueError(f"protocol fallback: {negotiated}")
            if (directory / "probe.body").read_bytes() != b"x" * 1024:
                raise ValueError("probe payload mismatch")
            return negotiated
        time.sleep(.05)
    raise TimeoutError("readiness/certificate validation failed")


def measure(args, case, repeat, output, tool=None, requests=None):
    tls = case.startswith("tls")
    direct = case.startswith("direct-")
    downstream_h2 = case in ("h2c", "tls-h2", "direct-h2c")
    name = f"{tool or case}-{repeat}"
    with tempfile.TemporaryDirectory(prefix="rustbalancer-protocol-") as temp, ExitStack() as stack:
        directory = Path(temp)
        port, upstream = available_ports(2)
        if downstream_h2:
            (directory / "index.html").write_bytes(b"x" * 1024)
            fixture = ["nghttpd", "--no-tls", "-a", "127.0.0.1", "-d", str(directory), str(upstream)]
        else:
            fixture = [sys.executable, str(ROOT / "tools/http_fixture.py"), str(upstream), "--delay-ms", "20" if case == "slow" else "0"]
        fixture_process = stack.enter_context(running(fixture, output, name + "-fixture"))
        probe(fixture_process, f"http://127.0.0.1:{upstream}/", "h2" if downstream_h2 else "http1", directory)
        certificate = directory / "cert.pem"
        key = directory / "key.pem"
        config = f"[http]\nlisten='127.0.0.1:{port}'\nmax_in_flight=128\n"
        if tls:
            subprocess.run(["openssl", "req", "-x509", "-newkey", "rsa:2048", "-nodes", "-days", "1",
                            "-subj", "/CN=127.0.0.1", "-addext", "subjectAltName=IP:127.0.0.1",
                            "-keyout", str(key), "-out", str(certificate)], check=True, capture_output=True, timeout=20)
            key.chmod(0o600)
            config += f"[tls]\ncertificate_file='{certificate}'\nprivate_key_file='{key}'\n"
        config += f"[[routes]]\npath_prefix='/'\nprotocol='{'h2c' if downstream_h2 else 'http1'}'\nupstream='127.0.0.1:{upstream}'\n"
        config_path = directory / "proxy.toml"
        config_path.write_text(config)
        command = [args.rustbalancer, "--config", str(config_path), "run-http"]
        if tool:
            profile = output / f"{tool}-{repeat}.out"
            options = [f"--callgrind-out-file={profile}"] if tool == "callgrind" else [f"--dhat-out-file={profile}"]
            command = ["valgrind", f"--tool={tool}", *options, "--num-callers=30", *command]
        env = dict(os.environ, TOKIO_WORKER_THREADS="1", RUST_LOG="off")
        process = fixture_process if direct else stack.enter_context(running(command, output, name + "-proxy", env, bounded_files if tool else None))
        uri = f"{'https' if tls else 'http'}://127.0.0.1:{upstream if direct else port}/"
        negotiated = probe(process, uri, "h2" if downstream_h2 else "http1", directory, certificate if tls else None)
        log_path = output / (name + ".tsv")
        client = ["h2load", "-t1", "-c16", "-m1", f"--log-file={log_path}"]
        if not downstream_h2:
            client += ["--h1"]
        if tool:
            client += ["-n", str(requests)]
        else:
            warmup = [part for part in client if not part.startswith("--log-file=")] + ["-D", "5", uri]
            with (output / (name + "-warmup.log")).open("w") as log:
                with load_child(warmup, stdout=log, stderr=subprocess.STDOUT, preexec_fn=bounded_files) as warmed:
                    warmed.wait(timeout=30)
            warm_result = summary((output / (name + "-warmup.log")).read_text())
            if warmed.returncode or not warm_result["succeeded"] or any(warm_result[key] for key in ["failed", "errored", "timeout"]):
                raise RuntimeError("warmup failed")
            client += ["-D", str(args.seconds)]
        client += [uri]
        started = time.monotonic()
        wall_started = time.time()
        samples = []
        with (output / (name + ".log")).open("w") as log:
            child = stack.enter_context(load_child(client, stdout=log, stderr=subprocess.STDOUT, preexec_fn=bounded_files))
            try:
                while child.poll() is None:
                    samples.append({"elapsed": time.monotonic() - started, **resources(process.pid)})
                    if process.poll() is not None or fixture_process.poll() is not None:
                        raise RuntimeError("proxy/fixture died during measurement")
                    if time.monotonic() - started > (180 if tool else args.seconds + 40):
                        raise TimeoutError("load child deadline")
                    time.sleep(.25)
            finally:
                if child.poll() is None:
                    child.kill()
                child.wait()
        elapsed = time.monotonic() - started
        wall_elapsed = time.time() - wall_started
        clock_gap = abs(wall_elapsed - elapsed)
        if process.poll() is not None or fixture_process.poll() is not None:
            raise RuntimeError("proxy/fixture exited before cleanup")
        text = (output / (name + ".log")).read_text()
        result = summary(text)
        logged = histogram(log_path)
        if logged["completed"] != result["succeeded"]:
            raise ValueError("latency log and h2load success totals differ")
        item = {"case": case, "repeat": repeat, "tool": tool, "command": client,
                "elapsed_monotonic_seconds": elapsed, "elapsed_wall_seconds": wall_elapsed,
                "clock_gap_seconds": clock_gap,
                "proxy_command": None if direct else command, "protocol_verified_by_curl": negotiated,
                "sample_scope": "fixture" if direct else "proxy",
                "settings": {"tls": tls, "upstream": "h2c" if downstream_h2 else "http1",
                             "clients": 16, "max_streams_per_client": 1, "workers": 1,
                             "backends": 1, "body_bytes": 1024, "backend_delay_ms": 20 if case == "slow" else 0},
                **result, **logged, "samples": samples,
                "passed": child.returncode == 0 and result["succeeded"] > 0 and
                          clock_gap <= 1.0 and
                          result["failed"] == result["errored"] == result["timeout"] == logged["logged_errors"] == 0}
        log_path.unlink()
    if tool:
        if tool == "dhat":
            data = json.loads(profile.read_text())
            item["allocations"] = {"total_bytes": sum(p["tb"] for p in data["pps"]),
                                   "total_blocks": sum(p["tbk"] for p in data["pps"])}
        else:
            with profile.open() as stream:
                if not any(line.startswith("summary:") for line in stream):
                    raise ValueError("incomplete callgrind profile")
    return item


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--rustbalancer", required=True)
    parser.add_argument("--output", type=Path, required=True)
    parser.add_argument("--mode", choices=["protocols", "profiles"], default="protocols")
    parser.add_argument("--profile-case", choices=["http1", "h2c"], default="http1")
    parser.add_argument("--seconds", type=int, default=30)
    parser.add_argument("--repeats", type=int, default=3)
    parser.add_argument("--requests", type=int, default=5000)
    parser.add_argument("--smoke", action="store_true")
    args = parser.parse_args()
    if sys.platform != "linux":
        parser.error("run on Linux or inside WSL")
    signal.signal(signal.SIGTERM, interrupted)
    if not 1 <= args.seconds <= 300 or not 3 <= args.repeats <= 10 or not 200 <= args.requests <= 100000:
        parser.error("seconds=1..300, repeats=3..10, requests=200..100000 required")
    args.rustbalancer = binary(args.rustbalancer)
    for required in ["h2load", "nghttpd", "curl", "openssl", *(["valgrind"] if args.mode == "profiles" else [])]:
        try:
            binary(required)
        except ValueError as exc:
            parser.error(str(exc))
    output = args.output.resolve()
    if output.is_relative_to(ROOT.resolve()):
        parser.error("output must be outside the checkout")
    output.mkdir(parents=True, exist_ok=False)
    sources = {}
    for name in ["protocol_baseline.py", "http_fixture.py", "compare_http.py", "endurance_http.py"]:
        content = (ROOT / "tools" / name).read_bytes()
        (output / f"source-{name}").write_bytes(content)
        sources[name] = hashlib.sha256(content).hexdigest()
    if args.smoke:
        args.seconds = 1
        if args.mode == "profiles":
            args.requests = 200
    report = {"started_at_utc": datetime.now(timezone.utc).isoformat(), "system": platform.platform(),
              "commit": subprocess.check_output(["git", "rev-parse", "HEAD"], cwd=ROOT, text=True).strip(),
              "binary_sha256": hashlib.sha256(Path(args.rustbalancer).read_bytes()).hexdigest(),
              "logical_cpus": os.cpu_count(), "ram_bytes": os.sysconf("SC_PHYS_PAGES") * os.sysconf("SC_PAGE_SIZE"),
              "cpu_model": next((line.split(":", 1)[1].strip() for line in Path("/proc/cpuinfo").read_text().splitlines() if line.startswith("model name")), None),
              "compiler": version(["rustc", "--version"]),
              "harness_sha256": hashlib.sha256(Path(__file__).read_bytes()).hexdigest(),
              "source_sha256": sources,
              "dirty_paths": subprocess.check_output(["git", "status", "--porcelain"], cwd=ROOT, text=True).splitlines(),
              "requested_seconds": args.seconds, "requested_repeats": 1 if args.smoke else args.repeats,
              "h2load": version(["h2load", "--version"]), "network": network_state(),
              "smoke_only": args.smoke, "mode": args.mode, "passed": False, "runs": [],
              "limitations": ["Shared host; TLS identity/payload/protocol verified separately by curl.",
                              "Bulk requests check HTTP status/completion; payload is checked by preflight only.",
                              "Warmup is a separate client invocation; fixed 0.1ms percentile buckets cap at 10000ms.",
                              "Valgrind includes startup/readiness/shutdown; not native CPU time."]}
    def save():
        (output / "results.json").write_text(json.dumps(report, indent=2) + "\n")
    save()
    try:
        if args.mode == "protocols":
            cases = ["direct-http1", "http1", "direct-h2c", "h2c", "tls-http1", "tls-h2", "slow"]
            for repeat in range(1 if args.smoke else args.repeats):
                for case in cases[repeat:] + cases[:repeat]:
                    item = measure(args, case, repeat + 1, output)
                    report["runs"].append(item); save()
                    print(case, repeat + 1, "PASS" if item["passed"] else "FAIL", flush=True)
                    if not item["passed"]:
                        raise RuntimeError(f"workload failed: {case}")
        else:
            for tool, count in [("callgrind", args.requests), ("dhat", 100), ("dhat", args.requests)]:
                item = measure(args, args.profile_case, count, output, tool, count)
                report["runs"].append(item); save()
                print(tool, count, "PASS" if item["passed"] else "FAIL", flush=True)
                if not item["passed"]:
                    raise RuntimeError("profile workload failed")
        if args.mode == "protocols":
            report["median_of_runs"] = aggregate(report["runs"])
        report["passed"] = True
    except (Exception, KeyboardInterrupt) as exc:
        report["error"] = f"{type(exc).__name__}: {exc}"
    finally:
        report["finished_at_utc"] = datetime.now(timezone.utc).isoformat()
        save()
    return 0 if report["passed"] else 1


if __name__ == "__main__":
    sys.exit(main())
