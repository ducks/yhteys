"""No Freenet. Serve three signed public stages on loopback for the reader."""

import json
import shutil
import sys
import tempfile
import threading
from functools import partial
from http.server import SimpleHTTPRequestHandler, ThreadingHTTPServer
from pathlib import Path

from feed_demo import EXAMPLES, NAMES, hashes, peer, revision_b, run


class Quiet(SimpleHTTPRequestHandler):
    def log_message(self, *args):
        pass


def main(cli):
    with tempfile.TemporaryDirectory(prefix="feed-mock-") as tmp:
        root = Path(tmp)
        hub = root / "reader"
        hub.mkdir()
        public = root / "public"
        web = public / "v1/contract/web"
        web.mkdir(parents=True)
        contracts = {name: "1" * 31 + str(n) for n, name in enumerate(NAMES, 2)}

        def stage(name):
            pub = root / name
            plan = json.loads(run(pub, cli, "publish", "--target", "web", "--dry-run"))
            shutil.copytree(pub / plan["stage"], web / contracts[name])

        with ThreadingHTTPServer(
            ("127.0.0.1", 0), partial(Quiet, directory=str(public))
        ) as server:
            config = f"version = 0\ngateway_port = {server.server_port}\n"
            for name in NAMES:
                pub = shutil.copytree(EXAMPLES / name, root / name)
                did = run(pub, cli, "identity", "init")
                config += peer(name, did, contracts[name])
                stage(name)
            (hub / "yhteys.toml").write_text(config)
            for name in NAMES:
                run(hub, cli, "feed", "follow", name)
            threading.Thread(target=server.serve_forever, daemon=True).start()
            try:
                print("SIMULATED gateway, signed A")
                print(run(hub, cli, "feed", "sync"))
                revision_b(root / "placeville")
                for name in ("moist", "placeville"):
                    (web / contracts[name]).rename(root / (name + "-old"))
                stage("placeville")
                print("SIMULATED gateway, signed B and unavailable Moist")
                print(run(hub, cli, "feed", "sync", code=1))
                run(hub, cli, "feed", "build", "--offline")
                before = hashes(hub)
            finally:
                server.shutdown()
        (hub / "dist-feed").rename(hub / "first")
        run(hub, cli, "feed", "build", "--offline")
        assert hashes(hub) == before
        feed = json.loads((hub / "dist-feed/feed.json").read_text())
        assert [(i["source"], i["sequence"], i["status"]) for i in feed["items"]] == [
            ("moist", 1, "stale"),
            ("placeville", 2, "current"),
            ("void", 1, "current"),
        ]
        print("Repeat after mock shutdown", before)
        if len(sys.argv) == 3:
            shutil.copytree(hub / "dist-feed", sys.argv[2])


if __name__ == "__main__":
    main(Path(sys.argv[1]).resolve())
