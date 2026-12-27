"""Negative tests against a deliberately untrusted loopback mock gateway."""
from http.server import HTTPServer, BaseHTTPRequestHandler
from pathlib import Path
import subprocess
import sys
import tempfile
import threading
import unittest

BIN = Path(sys.argv.pop(1)).resolve()


class Redirect(BaseHTTPRequestHandler):
    def do_GET(self):
        self.server.paths.append(self.path)
        self.send_response(302)
        self.send_header("Location", "/forbidden")
        self.end_headers()

    def log_message(self, *args):
        pass


class Transport(unittest.TestCase):
    def test_redirect_and_offline(self):
        with tempfile.TemporaryDirectory() as tmp, HTTPServer(("127.0.0.1", 0), Redirect) as server:
            cfg = Path("examples/aggregator/yhteys.toml").read_text()
            Path(tmp, "yhteys.toml").write_text(cfg.replace("7509", str(server.server_port)))
            server.paths = []
            thread = threading.Thread(target=server.serve_forever, daemon=True)
            thread.start()
            try:
                result = subprocess.run([BIN, "sync"], cwd=tmp, capture_output=True, timeout=10)
                self.assertEqual(result.returncode, 1)
                self.assertIn(b"302", result.stderr)
                self.assertEqual(len(server.paths), 2)
                self.assertNotIn("/forbidden", server.paths)
                server.paths.clear()
                result = subprocess.run([BIN, "collections", "build", "--offline"],
                                        cwd=tmp, capture_output=True, timeout=10)
                self.assertEqual(result.returncode, 1)
                self.assertIn(b"missing verified publication", result.stderr)
                self.assertEqual(server.paths, [])
            finally:
                server.shutdown()
                thread.join()


if __name__ == "__main__":
    unittest.main()
