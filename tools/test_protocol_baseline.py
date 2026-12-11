"""Reject corrupt/missing benchmark output instead of treating it as success."""

from pathlib import Path
import os
import shutil
import signal
import subprocess
import sys
import tempfile
import time
import unittest
from unittest.mock import Mock, patch

from protocol_baseline import histogram, probe, summary
from compare_http import ROOT


@unittest.skipUnless(sys.platform == "linux" and all(shutil.which(tool) for tool in ["h2load", "nghttpd", "curl", "openssl", "rustc"]), "Linux protocol tools required")
class Cancellation(unittest.TestCase):
    def test_sigterm_saves_failure_and_reaps_fixture_and_load_children(self):
        # Cancel during the first direct-backend warmup; no proxy binary is needed.
        with tempfile.TemporaryDirectory() as temp:
            output = Path(temp) / "run"
            process = subprocess.Popen([sys.executable, str(ROOT / "tools/protocol_baseline.py"),
                                        "--rustbalancer", sys.executable, "--output", str(output), "--smoke"],
                                       cwd=ROOT, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
            try:
                deadline = time.monotonic() + 15
                while not (output / "direct-http1-1-warmup.log").exists():
                    self.assertIsNone(process.poll(), "runner exited before warmup")
                    self.assertLess(time.monotonic(), deadline, "warmup did not start")
                    time.sleep(.02)
                children = Path(f"/proc/{process.pid}/task/{process.pid}/children").read_text().split()
                self.assertTrue(children)
                process.send_signal(signal.SIGTERM)
                self.assertEqual(process.wait(timeout=15), 1)
                import json
                report = json.loads((output / "results.json").read_text())
                self.assertFalse(report["passed"])
                self.assertIn("KeyboardInterrupt", report["error"])
                self.assertTrue(all(not Path(f"/proc/{pid}").exists() for pid in children))
            finally:
                if process.poll() is None:
                    process.terminate()
                    try:
                        process.wait(timeout=15)
                    except subprocess.TimeoutExpired:
                        process.kill(); process.wait()


class ProtocolResults(unittest.TestCase):
    def test_readiness_rejects_protocol_fallback_and_corrupt_payload(self):
        process = Mock(); process.poll.return_value = None
        with tempfile.TemporaryDirectory() as temp:
            directory = Path(temp)
            (directory / "probe.body").write_bytes(b"wrong")
            with patch("protocol_baseline.subprocess.run", return_value=Mock(returncode=0, stdout=b"1.1")):
                with self.assertRaisesRegex(ValueError, "protocol fallback"):
                    probe(process, "https://127.0.0.1:1/", "h2", directory, directory / "cert.pem")
            with patch("protocol_baseline.subprocess.run", return_value=Mock(returncode=0, stdout=b"2")):
                with self.assertRaisesRegex(ValueError, "payload mismatch"):
                    probe(process, "http://127.0.0.1:1/", "h2", directory)

    def test_histogram_excludes_failed_streams_and_rounds_up(self):
        with tempfile.TemporaryDirectory() as temp:
            path = Path(temp) / "requests.tsv"
            path.write_text("1\t200\t101\n2\t-1\t500000\n3\t503\t1000\n")
            result = histogram(path)
            self.assertEqual(result, {"completed": 1, "logged_errors": 2, "p95_ms": .2, "p99_ms": .2})
            path.write_text("incomplete\n")
            with self.assertRaises(ValueError):
                histogram(path)

    def test_missing_summary_or_rate_is_an_error(self):
        with self.assertRaises(ValueError):
            summary("client exited early")
        text = "requests: 10 total, 10 started, 9 done, 8 succeeded, 1 failed, 1 errored, 0 timeout\n"
        with self.assertRaises(ValueError):
            summary(text)
        result = summary("finished in 1.00s, 8.00 req/s, 1MB/s\n" + text)
        self.assertEqual(result["failed"], 1)
        self.assertEqual(result["succeeded"], 8)


if __name__ == "__main__":
    unittest.main()
