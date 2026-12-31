"""Signed stages, simulated hostile gateway, independent reader processes."""

import json
import shutil
import subprocess as sp
import sys
import tempfile
import threading
import unittest
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
from pathlib import Path

from feed_demo import EXAMPLES, peer, revision_b, run

CLI = Path(sys.argv.pop(1)).resolve()
CONTRACT = "11111111111111111111111111111112"


class Handler(BaseHTTPRequestHandler):
    def log_message(self, *args):
        pass

    def do_GET(self):
        key = self.path.removeprefix(f"/v1/contract/web/{CONTRACT}/") or "index.html"
        self.server.requests.append(key)
        if key == self.server.hold:
            self.server.started.set()
            self.server.resume.wait(10)
            return
        data = self.server.files.get(key)
        self.send_response(404 if data is None else 200)
        self.end_headers()
        if data is not None:
            self.wfile.write(data)


class Feed(unittest.TestCase):
    def setUp(self):
        tmp = tempfile.TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        root = Path(tmp.name)
        self.hub = root / "reader"
        self.hub.mkdir()
        self.pub = shutil.copytree(EXAMPLES / "placeville", root / "publisher")
        self.did = run(self.pub, CLI, "identity", "init")
        server = self.server = ThreadingHTTPServer(("127.0.0.1", 0), Handler)
        server.hold = None
        server.requests = []
        server.started = threading.Event()
        server.resume = threading.Event()
        server.files = self.a = self.stage()
        threading.Thread(target=server.serve_forever, daemon=True).start()
        self.addCleanup(server.server_close)
        self.addCleanup(server.shutdown)
        self.addCleanup(server.resume.set)
        self.configure(self.did)

    def configure(self, did):
        (self.hub / "yhteys.toml").write_text(
            f"version = 0\ngateway_port = {self.server.server_port}\n"
            + peer("placeville", did, CONTRACT)
        )

    def stage(self):
        plan = json.loads(run(self.pub, CLI, "publish", "--target", "web", "--dry-run"))
        tree = self.pub / plan["stage"]
        return {
            p.relative_to(tree).as_posix(): p.read_bytes()
            for p in tree.rglob("*")
            if p.is_file()
        }

    def feed(self, args, code=0):
        return run(self.hub, CLI, "feed", *args.split(), code=code)

    def row(self):
        self.feed("build --offline")
        return json.loads((self.hub / "dist-feed/feed.json").read_text())["items"][0]

    def test_atomic_update_and_fork(self):
        self.feed("follow placeville")
        self.feed("sync")
        a = self.row()
        self.assertEqual(a["logical_id"], "placeville/flood-1")
        revision_b(self.pub)
        fork = shutil.copytree(self.pub, self.pub.parent / "fork")
        b = self.stage()
        path = "news/flood.html"
        self.server.files = dict(b, **{path: b[path] + b"!"})
        self.feed("sync", 1)
        self.assertEqual(self.row(), dict(a, status="stale"))
        self.server.files = b
        self.server.hold = path
        with sp.Popen([CLI, "feed", "sync"], cwd=self.hub) as proc:
            try:
                self.assertTrue(self.server.started.wait(5))
            finally:
                proc.kill()
                proc.wait()
                self.server.hold = None
                self.server.resume.set()
        self.assertEqual(self.row(), dict(a, status="stale"))
        self.server.requests.clear()
        stats = json.loads(self.feed("sync"))["asset_bytes"]
        self.assertEqual(stats["fetched"], len(b[path]))
        self.assertEqual(
            stats["reused"], len(b["index.html"]) + len(b["news/shared.css"])
        )
        self.assertNotIn("news/shared.css", self.server.requests)
        updated = self.row()
        self.assertEqual(updated["sequence"], 2)
        self.assertEqual(updated["id"], a["id"])
        self.server.files = self.a
        self.feed("sync", 1)
        self.assertEqual(self.row(), dict(updated, status="stale"))
        (self.pub / "b/news/flood.html").write_text("<p>Fork</p>")
        run(self.pub, CLI, "publish", "--target", "web", "--dry-run", code=1)
        self.pub = fork
        (fork / "b/news/flood.html").write_text("<p>Fork</p>")
        self.server.files = self.stage()
        self.feed("sync", 1)
        self.server.files = b
        self.feed("sync", 1)
        self.assertEqual(self.row(), dict(updated, status="stale"))
        self.assertTrue(
            json.loads((self.hub / ".yhteys/feed.json").read_text())["placeville"][
                "conflict"
            ]
        )

    def test_rotation_and_unknown_pin(self):
        self.feed("follow placeville")
        self.feed("sync")
        (self.pub / ".yhteys").rename(self.pub / "old-state")
        new = run(self.pub, CLI, "identity", "init")
        revision_b(self.pub)
        self.server.files = self.stage()
        self.feed("sync", 1)
        self.configure(new)
        self.feed("sync", 1)
        self.feed("follow placeville", 1)
        self.feed("follow placeville --replace-key wrong", 1)
        self.feed("follow placeville --replace-key " + self.did)
        self.assertEqual(self.row()["status"], "stale")
        self.feed("sync")
        self.assertEqual(self.row()["origin"]["publisher"], new)
        self.server.files = self.a
        self.feed("sync", 1)

    def test_fail_closed(self):
        self.feed("follow placeville")
        bad = self.a["inventory.json"].replace(b"news/flood.html", b"../outside.html")
        for files in [
            dict(self.a, **{"inventory.json": bad}),
            dict(self.a, **{"inventory.json": self.a["inventory.json"] + b" "}),
            {k: v for k, v in self.a.items() if k != "inventory.json"},
        ]:
            self.server.files = files
            self.assertEqual(json.loads(self.feed("sync", 1))["status"], "unavailable")
        self.assertFalse(any("outside" in p for p in self.server.requests))
        self.feed("follow placeville --metadata-only", 1)
        self.server.files = self.a
        self.feed("sync")
        row = self.row()
        (self.hub / ".yhteys/blobs" / row["asset_sha256"]).write_bytes(
            b"corrupted cache"
        )
        self.feed("build --offline", 1)
        self.feed("sync")
        self.assertEqual(self.row(), row)

    def test_metadata_only_and_escape(self):
        (self.pub / ".yhteys/yhteys.json").unlink()
        cfg = self.pub / "yhteys.toml"
        cfg.write_text(
            cfg.read_text()
            .replace("inventory = true", "inventory = false")
            .replace("Flood bulletin", "<script>")
            .replace("The east", "<img> & east")
        )
        self.server.files = self.stage()
        self.feed("follow placeville --metadata-only")
        self.feed("sync")
        row = self.row()
        self.assertEqual(row["verification"], "metadata-only")
        self.assertIsNone(row["content_sha256"])
        page = (self.hub / "dist-feed/index.html").read_text()
        self.assertIn("&lt;script&gt;", page)
        self.assertIn("&lt;img&gt; &amp;", page)
        self.assertNotIn("<script>", page)
        self.assertNotIn("news/flood.html", self.server.requests)


if __name__ == "__main__":
    unittest.main()
