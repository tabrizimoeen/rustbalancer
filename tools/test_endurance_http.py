"""Failure-injection checks for the endurance measurement and acceptance gates."""

import asyncio
import unittest
from unittest.mock import patch

from endurance_http import Window, evaluate, phase, resources, response


class Measurements(unittest.TestCase):
    def test_cpu_sample_handles_parentheses_in_process_name(self):
        # /proc stat comm may contain spaces and closing parentheses.
        fields = ["S"] + ["0"] * 10 + ["150", "50"] + ["0"] * 10
        def contents(path):
            if path.name == "status":
                return "VmRSS: 1234 kB\n"
            return "99 (worker ) name) " + " ".join(fields)
        with (patch("pathlib.Path.read_text", contents),
              patch("pathlib.Path.iterdir", return_value=iter(["a", "b"])),
              patch("endurance_http.os.sysconf", return_value=100, create=True)):
            self.assertEqual(resources(99), {"rss_kib": 1234,
                                             "file_descriptors": 2, "cpu_seconds": 2.0})

    def test_errors_are_not_success_latency_and_histogram_is_bounded(self):
        window = Window()
        window.record(.00101, "a")
        window.record(.002, "b")
        window.record(90, error="timeout")
        result = window.report(1)
        self.assertEqual(result["p99_ms"], 2)
        self.assertEqual(result["p50_ms"], 1.1)
        self.assertEqual(result["error_rate"], 1 / 3)
        window.record(90, "a")
        self.assertEqual(max(window.histogram), 100000)

    def test_stress_errors_allowed_but_recovery_errors_fail(self):
        window = Window()
        window.record(.001, "a")
        window.record(.002, error="http_503")
        result = {"name": "stress-128", **window.report(1), "samples": []}
        self.assertEqual(evaluate([result], {"a"}, 0, 1000), [])
        result["name"] = "recovery"
        self.assertTrue(evaluate([result], {"a"}, 0, 1000))

    def test_bad_interval_is_not_hidden_by_aggregate(self):
        window = Window()
        window.record(.001, "a")
        result = {"name": "soak", **window.report(1), "samples": []}
        window.record(.1, error="timeout")
        result["samples"].append(window.report(1))
        self.assertTrue(evaluate([result], {"a"}, 0, 1000))


class Responses(unittest.IsolatedAsyncioTestCase):
    async def read(self, raw):
        reader = asyncio.StreamReader()
        reader.feed_data(raw)
        reader.feed_eof()
        return await response(reader, b"xxx", {"a"})

    async def test_validated_body_and_backend(self):
        raw = b"HTTP/1.1 200 OK\r\nContent-Length: 3\r\nX-Backend: a\r\n\r\nxxx"
        self.assertEqual(await self.read(raw), ("a", None, False))
        for invalid in [raw[:-1] + b"y", raw.replace(b"X-Backend: a", b"X-Backend: z")]:
            with self.assertRaises(ValueError):
                await self.read(invalid)
        with self.assertRaises(asyncio.IncompleteReadError):
            await self.read(raw[:-1])

    async def test_overload_is_counted_and_connection_closed(self):
        self.assertEqual(await self.read(b"HTTP/1.1 503 Busy\r\nContent-Length: 0\r\n\r\n"),
                         (None, "http_503", True))

    async def test_phase_counts_corruption_and_releases_workers(self):
        class Alive:
            pid = 0

            def poll(self):
                return None

        async def handler(reader, writer):
            try:
                await reader.readuntil(b"\r\n\r\n")
                writer.write(b"HTTP/1.1 200 OK\r\nContent-Length: 3\r\nX-Backend: a\r\n\r\nbad")
                await writer.drain()
            except (asyncio.IncompleteReadError, ConnectionError):
                pass
            finally:
                writer.close()
                try:
                    await writer.wait_closed()
                except ConnectionError:
                    pass

        server = await asyncio.start_server(handler, "127.0.0.1", 0)
        try:
            # Leave time for loop startup under asyncio debug mode on busy WSL
            # hosts; 150ms could expire before a corrupt response was observed.
            result = await phase(server.sockets[0].getsockname()[1], 2, 2, .1,
                                 b"xxx", {"a"}, Alive(), Alive(), "load", lambda sample: None)
            self.assertEqual(result["completed"], 0)
            self.assertGreater(result["errors"]["invalid_response"], 0)
            self.assertTrue(evaluate([result], {"a"}, 0, 1000))
        finally:
            server.close()
            await server.wait_closed()

    async def test_process_death_fails_the_phase(self):
        class Dead:
            def poll(self):
                return 1

        with self.assertRaisesRegex(RuntimeError, "exited"):
            await phase(1, 1, .1, .02, b"xxx", {"a"}, Dead(), Dead(), "load", lambda sample: None)


if __name__ == "__main__":
    unittest.main()
