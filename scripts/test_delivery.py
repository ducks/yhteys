"""Offline CLI tests with a fake fdev and a loopback HTTP reader."""
from http.server import BaseHTTPRequestHandler, HTTPServer
import json
import os
from pathlib import Path
import shutil
import subprocess
import sys
import tempfile
import threading
import unittest

CLI = Path(sys.argv.pop(1)).resolve()
SITE = Path("examples/placeville")
CONTRACT = "11111111111111111111111111111112"


class Gateway(BaseHTTPRequestHandler):
    def log_message(self, *args):
        pass

    def do_GET(self):
        prefix = f"/v1/contract/web/{CONTRACT}/"
        path = self.path.removeprefix(prefix) or "index.html"
        data = self.server.files.get(path)
        self.send_response(404 if data is None else 200)
        self.end_headers()
        if data is not None:
            self.wfile.write(data)


class Delivery(unittest.TestCase):
    def setUp(self):
        tmp = tempfile.TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        self.root = shutil.copytree(SITE, Path(tmp.name)/"publisher")
        self.config = self.root/"yhteys.toml"
        self.state = self.root/".yhteys/delivery/lab.json"
        self.export = self.root/".yhteys/discovery/lab.json"
        self.server = HTTPServer(("127.0.0.1", 0), Gateway)
        self.addCleanup(self.server.server_close)
        self.server.files = {}
        self.config.write_text(self.config.read_text().replace("7503", str(self.server.server_port)))
        tool = self.root/"fdev"
        tool.write_text(f"""#!/bin/sh
if [ "$2" = list ]; then echo placeville {CONTRACT}; exit 0; fi
echo send >> calls
test -f lost && exit 1
echo {CONTRACT}
""")
        tool.chmod(0o700)
        self.did = self.cli("identity init")

    def cli(self, args, fail=False):
        result = subprocess.run([CLI, *args.split()], cwd=self.root, text=True,
                                capture_output=True, env=dict(os.environ, PATH=str(self.root)),
                                timeout=12)
        self.assertEqual(result.returncode, int(fail), result.stderr)
        return result.stdout.strip()

    def serve(self, plan):
        stage = self.root/plan["stage"]
        self.server.files = {p.relative_to(stage).as_posix(): p.read_bytes()
                             for p in stage.rglob("*") if p.is_file()}

    def test_recovery(self):
        send = "publish --target lab --execute"
        verify = "verify-delivery --target lab"
        # Each CLI invocation starts a fresh process.
        a = json.loads(self.cli(send))
        self.assertTrue(json.loads(self.state.read_text())["submitted"])
        self.assertFalse(self.export.exists())
        self.serve(a)
        threading.Thread(target=self.server.serve_forever, daemon=True).start()
        self.addCleanup(self.server.shutdown)
        self.cli(verify)
        original = self.export.read_bytes()
        self.assertEqual(json.loads(original)["publisher"], self.did)
        repeat = json.loads(self.cli(send))["preview"]
        self.assertEqual(repeat["transfer"], "none")
        self.assertFalse(any(repeat[k] for k in ("added", "changed", "removed")))
        self.config.write_text(self.config.read_text().replace('source = "a"', 'source = "b"'))
        self.cli(send+" --update", fail=True)  # body-only change at same sequence
        self.config.write_text(self.config.read_text().replace("sequence = 1", "sequence = 2")
                               .replace("nine", "ten"))
        (self.root/"lost").touch()
        b = json.loads(self.cli(send+" --update", fail=True))
        self.assertEqual(list(b["preview"]["changed"]), ["news/market.html"])
        self.assertEqual(list(b["preview"]["removed"]), ["news/map.html"])
        self.cli(send+" --update", fail=True)
        self.assertEqual((self.root/"calls").read_text().splitlines(), ["send", "send"])
        self.cli(verify, fail=True)  # valid A is stale
        self.serve(b)
        files = self.server.files
        manifest = files["yhteys.json"]
        files["yhteys.json"] = manifest.replace(b"Saturday", b"Sunday")
        self.cli(verify, fail=True)
        files["yhteys.json"] = json.dumps(json.loads((SITE/"majakka-v1.json").read_text())
                                          ["manifest"], separators=(",", ":")).encode()
        self.cli(verify, fail=True)  # valid B, wrong publisher
        files["yhteys.json"] = manifest
        files["news/shared.css"] += b" "
        self.cli(verify, fail=True)
        self.serve(b)
        self.server.files["news/map.html"] = b"retained"
        self.cli(verify, fail=True)
        self.assertEqual(self.export.read_bytes(), original)
        state = json.loads(self.state.read_text())
        self.assertEqual(state["verified"]["manifest"]["release"]["sequence"], 1)
        self.assertFalse(state["submitted"])
        self.serve(b)
        self.assertEqual(json.loads(self.cli(verify))["verified"], 2)
        self.assertEqual(len(list((self.root/".yhteys/receipts").glob("*-verified.json"))), 2)
        self.assertIsNone(json.loads(self.state.read_text())["pending"])

    def test_unavailable_and_retry(self):
        self.server.server_close()
        (self.root/"lost").touch()
        args = "publish --target lab --execute"
        self.cli(args, fail=True)
        self.cli("verify-delivery --target lab", fail=True)
        (self.root/"lost").unlink()
        self.cli(args+" --retry")
        self.assertIsNone(json.loads(self.state.read_text())["verified"])
        self.assertFalse(self.export.exists())

    def test_unsafe(self):
        for name, content in [("secrets.html", "secret"), ("test.css", "-----BEGIN PRIVATE KEY-----"),
                              (".env", "token"), ("page.html", '<a href="../index.html">escape</a>')]:
            file = self.root/"a"/name
            file.write_text(content)
            self.cli("publish --target lab --dry-run", fail=True)
            file.unlink()
        (self.root/"a/link.html").symlink_to(self.root/".yhteys/publisher.key")
        self.cli("publish --target lab --dry-run", fail=True)
        self.assertFalse(self.state.exists())

    def test_discovery(self):
        record = json.loads((SITE/"majakka-v1.json").read_text())
        self.assertEqual(record["version"], 1)
        entry = record["manifest"]["release"]["entries"][0]
        self.assertEqual(record["path"], entry["path"])
        self.assertEqual(record["title"], entry["payload"]["title"])
        (self.root/"fixture.json").write_text(json.dumps(record["manifest"]))
        self.cli(f"manifest verify fixture.json --publisher {record['publisher']} --publication placeville")


if __name__ == "__main__":
    unittest.main()
