"""Sequential native and allocation comparison for TCP selection (Linux/WSL)."""
import argparse
from datetime import datetime, timezone
import hashlib
import json
import os
import signal
from pathlib import Path
import subprocess
import sys

from compare_http import ROOT, binary
from endurance_http import interrupted


def run_child(command, log, timeout):
    child = subprocess.Popen(command, stdout=log, stderr=subprocess.STDOUT, start_new_session=True)
    try:
        return child.wait(timeout=timeout)
    finally:
        if child.poll() is None:
            os.killpg(child.pid, signal.SIGTERM)
            try:
                child.wait(timeout=15)
            except subprocess.TimeoutExpired:
                os.killpg(child.pid, signal.SIGKILL); child.wait()


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--before", required=True)
    parser.add_argument("--after", required=True)
    parser.add_argument("--output", type=Path, required=True)
    parser.add_argument("--seconds", type=int, default=5)
    args = parser.parse_args()
    signal.signal(signal.SIGTERM, interrupted)
    if sys.platform != "linux" or not 1 <= args.seconds <= 60:
        parser.error("Linux/WSL required and seconds must be 1..60")
    binaries = {"before": binary(args.before), "after": binary(args.after)}
    output = args.output.resolve()
    if output.is_relative_to(ROOT.resolve()):
        parser.error("output must be outside checkout")
    output.mkdir(parents=True, exist_ok=False)
    report = {"passed": False, "started_at_utc": datetime.now(timezone.utc).isoformat(),
              "binary_sha256": {name: hashlib.sha256(Path(path).read_bytes()).hexdigest() for name,path in binaries.items()}, "steps": []}
    def save():
        (output / "results.json").write_text(json.dumps(report, indent=2) + "\n")
    save()
    try:
        for pool in [3,32,256]:
            for name in (["after","before"] if pool == 32 else ["before","after"]):
                path = output / f"native-{pool}-{name}.json"
                command = [sys.executable, str(ROOT/'tools/benchmark_algorithms.py'), '--rustbalancer',binaries[name], '--backends',str(pool), '--algorithms','least_connections','weighted_least_connections','consistent_hash', '--repeats','3','--seconds',str(args.seconds),'--warmup-seconds','1','--output',str(path)]
                with path.with_suffix('.log').open('w') as log:
                    result = run_child(command,log,1200)
                data=json.loads(path.read_text())
                report['steps'].append({'kind':'native','pool':pool,'binary':name,'command':command,'passed':result==0 and data['passed']})
                save();print('native',pool,name,report['steps'][-1]['passed'],flush=True)
                if not report['steps'][-1]['passed']:raise RuntimeError('native comparison failed')
        for pool in [3,32,256]:
            for name in binaries:
                path=output/f'alloc-{pool}-{name}'
                command=[sys.executable,str(ROOT/'tools/tcp_profile.py'),'--rustbalancer',binaries[name],'--output',str(path),'--pool-size',str(pool),'--requests','1000','--tools','dhat','--algorithms','least_connections','weighted_least_connections','consistent_hash']
                with path.with_suffix('.log').open('w') as log:
                    result=run_child(command,log,1200)
                data=json.loads((path/'results.json').read_text())
                report['steps'].append({'kind':'alloc','pool':pool,'binary':name,'command':command,'passed':result==0 and data['passed']})
                save();print('alloc',pool,name,report['steps'][-1]['passed'],flush=True)
                if not report['steps'][-1]['passed']:raise RuntimeError('allocation comparison failed')
        report['passed']=True
    except (Exception,KeyboardInterrupt) as exc:
        report['error']=f'{type(exc).__name__}: {exc}'
    finally:
        report['finished_at_utc']=datetime.now(timezone.utc).isoformat();save()
    return 0 if report['passed'] else 1


if __name__=='__main__':
    sys.exit(main())
