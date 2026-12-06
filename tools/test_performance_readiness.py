"""Check that readiness failures retain actionable environment diagnostics."""

from pathlib import Path
import tempfile
import unittest
from unittest.mock import Mock, patch

from compare_http import running, wait_ready


class Readiness(unittest.TestCase):
    def test_timeout_reports_probe_error_and_conntrack_pressure(self):
        process = Mock()
        process.poll.return_value = None
        with (patch("compare_http.time.monotonic", side_effect=[0, 0, 7]),
              patch("compare_http.time.sleep"),
              patch("compare_http.http.client.HTTPConnection") as connection,
              patch("compare_http.network_state", return_value={"nf_conntrack_count": 262144})):
            connection.return_value.request.side_effect = TimeoutError("timed out")
            with self.assertRaisesRegex(RuntimeError, "TimeoutError: timed out.*262144"):
                wait_ready(process, [50039])
            connection.return_value.close.assert_called_once()

    def test_child_failure_log_survives_context_cleanup(self):
        import sys

        with tempfile.TemporaryDirectory() as temp:
            directory = Path(temp)
            with self.assertRaisesRegex(RuntimeError, "startup failure"):
                with running([sys.executable, "-c", "print('startup failure', flush=True)"],
                             directory, "proxy") as process:
                    process.wait(timeout=5)
                    wait_ready(process, [50039])
            self.assertIn("startup failure", (directory / "proxy.log").read_text())
            self.assertIsNotNone(process.poll())


if __name__ == "__main__":
    unittest.main()
