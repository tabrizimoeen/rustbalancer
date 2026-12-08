"""Failure reports must survive an interrupted or timed-out baseline child."""

import json
from pathlib import Path
import subprocess
import sys
import tempfile
import unittest
from unittest.mock import patch

from baseline_http import main


class FailureReports(unittest.TestCase):
    def test_timeout_and_interrupt_are_saved_as_failures(self):
        for error in [subprocess.TimeoutExpired(["child"], 60), KeyboardInterrupt()]:
            with self.subTest(error=type(error).__name__), tempfile.TemporaryDirectory() as temp:
                output = Path(temp) / "run"
                argv = ["baseline_http", "--rustbalancer", sys.executable,
                        "--output", str(output), "--smoke"]
                with (patch("sys.argv", argv),
                      patch("baseline_http.binary", return_value=sys.executable),
                      patch("baseline_http.platform.platform", return_value="test-linux"),
                      patch("baseline_http.subprocess.check_output", return_value=b"test-revision"),
                      patch("baseline_http.subprocess.run", side_effect=error)):
                    self.assertEqual(main(), 1)
                report = json.loads((output / "matrix.json").read_text())
                self.assertFalse(report["passed"])
                self.assertIn(type(error).__name__, report["error"])
                self.assertTrue(report["smoke_only"])


if __name__ == "__main__":
    unittest.main()
