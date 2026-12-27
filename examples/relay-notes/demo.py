"""Disposable three-peer publication and readback. Only the lab runs fdev."""
import http.client
import json
import os
from pathlib import Path
import shutil
import socket
import subprocess
import sys
import tempfile
import time
import tomllib

ROOT = Path(__file__).resolve().parent
CLI = ROOT/"target/debug/yhteys"


def run(cwd, *args):
    return subprocess.check_output(args, text=True, cwd=cwd, timeout=90).strip()


def inside(work, publish_port):
    reader_port = int(os.environ["BERTH_API_PORT"])
    if (socket.if_nameindex() != [(1, "lo")] or reader_port == publish_port
            or os.environ["BERTH_NODE"] != "node-3"):
        raise RuntimeError("expected private Berth reader")
    os.environ.update(HOME=str(work), XDG_CONFIG_HOME=str(work/"config"),
                      XDG_CACHE_HOME=str(work/"cache"), XDG_DATA_HOME=str(work/"data"))
    pub, reader = work/"publisher", work/"reader"
    reader.mkdir()
    shutil.copytree(ROOT/"build/site", pub/"site")
    cfg = (ROOT/"build/yhteys.toml").read_text()
    info = tomllib.loads(cfg)["publication"]
    did = run(pub, CLI, "identity", "init")
    run(pub, "fdev", "website", "init", "test-journal")
    contract = dict(line.split() for line in run(pub, "fdev", "website", "list").splitlines())["test-journal"]
    (pub/"yhteys.toml").write_text(f'gateway_port = {publish_port}\n' + cfg + f'''
[[targets]]
name = "lab"
key = "test-journal"
contract = "{contract}"
''')
    (reader/"yhteys.toml").write_text(f'''version = 0
gateway_port = {reader_port}
[[peers]]
name = "journal"
origin = {{ publisher = "{did}", publication = "{info["id"]}" }}
endpoint = {{ transport = "freenet", contract = "{contract}" }}
[[collections]]
name = "journal"
sources = ["journal"]
limit = {len(info["resources"])}
''')
    plan = json.loads(run(pub, CLI, "publish", "--target", "lab", "--execute"))
    stage = pub/plan["stage"]
    print(f"node-1 accepted {contract} · {plan['manifest_sha256']}", flush=True)
    for attempt in range(4):
        try:
            run(reader, CLI, "sync")
            break
        except subprocess.CalledProcessError:
            if attempt == 3:
                raise
            time.sleep(2)
    for path in sorted(stage.iterdir()):
        conn = http.client.HTTPConnection("127.0.0.1", reader_port, timeout=10)
        try:
            conn.request("GET", f"/v1/contract/web/{contract}/{path.name}")
            resp = conn.getresponse()
            data = resp.read(1_048_577)
            if resp.status != 200 or data != path.read_bytes():
                raise RuntimeError(f"{path.name} differs on node-3, HTTP {resp.status}")
        finally:
            conn.close()
    print(f"node-3 verified {len(list(stage.iterdir()))} files", flush=True)


def main(berth):
    with tempfile.TemporaryDirectory(prefix="journal-") as tmp:
        work = Path(tmp)
        (work/"berth.toml").write_text('schema_version = 1\n[project]\nname = "journal"\n[network]\nnodes = 3\n')
        try:
            print(run(work, berth, "up", "--network-only"), flush=True)
            state = json.loads(run(work, berth, "ps", "--json"))
            ports = {p["name"]: p["api"] for p in state["nodes"] if p["peers"]}
            if state["status"] != "running" or len(set(ports.values())) != 3:
                raise RuntimeError("three connected peers required")
            subprocess.run([berth, "exec", "--node", "node-3", "--", sys.executable,
                            Path(__file__).resolve(), "--inside", work, str(ports["node-1"])],
                           cwd=work, check=True)
        finally:
            print(run(work, berth, "down"), flush=True)
        reader = work/"reader"
        run(reader, "unshare", "-Urn", CLI, "collections", "build", "--offline")
        data = reader/"dist-data/collections/journal.json"
        items = json.loads(data.read_text())["items"]
        entries = json.loads((work/"publisher/.yhteys/yhteys.json").read_text())["release"]["entries"]
        if [(i["payload"], i["revision"]) for i in items] != [(i["payload"], i["revision"]) for i in entries]:
            raise RuntimeError("reader snapshot mismatch")
        shutil.copyfile(data, ROOT/"build/journal.json")
        print(f"Verified {len(items)} posts offline · build/journal.json")


if __name__ == "__main__":
    if sys.argv[1] == "--inside":
        inside(Path(sys.argv[2]), int(sys.argv[3]))
    else:
        main(sys.argv[1])
