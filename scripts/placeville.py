"""Opt-in private Placeville proof. All keys and nodes are temporary."""
import json
import os
from pathlib import Path
import shutil
import socket
import subprocess as sp
import sys
import tempfile
import time

ROOT = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(ROOT/"examples/relay-notes"))
from resilience import Lab, run, require, env, X25519PrivateKey

CLI = Path(sys.argv[1]).resolve()


def proof(work):
    require(socket.if_nameindex() == [(1, "lo")], "expected only loopback")
    pub = work/"publisher"
    shutil.copytree(ROOT/"examples/placeville", pub)
    did = run(pub, CLI, "identity", "init")
    run(pub, "fdev", "website", "init", "placeville")
    address = dict(line.split() for line in run(pub, "fdev", "website", "list").splitlines())["placeville"]
    config = pub/"yhteys.toml"
    config.write_text(config.read_text().replace("11111111111111111111111111111112", address))
    print("Publisher", did, "contract", address, flush=True)

    def read(port, timeout=30):
        reader = work/f"reader-{port}"
        reader.mkdir(exist_ok=True)
        (reader/"yhteys.toml").write_text(f'''version = 0
gateway_port = {port}
[[peers]]
name = "market"
origin = {{ publisher = "{did}", publication = "placeville" }}
endpoint = {{ transport = "freenet", contract = "{address}" }}
''')
        deadline = time.monotonic() + timeout
        while True:
            try:
                run(reader, CLI, "sync", timeout=max(.1, deadline-time.monotonic()))
                result = sp.run([CLI, "verify-delivery", "--target", "lab"], cwd=pub,
                                env=env(pub), capture_output=True, text=True,
                                timeout=max(.1, deadline-time.monotonic()))
                if result.returncode == 0:
                    print(result.stdout.strip(), flush=True)
                    return json.loads(result.stdout)["verified"]
                error = result.stderr
            except RuntimeError as exc:
                error = str(exc)
            if time.monotonic() >= deadline:
                raise RuntimeError(error)
            time.sleep(.3)

    args = (CLI, "publish", "--target", "lab")
    for seq in (1, 2):
        if seq == 2:
            config.write_text(config.read_text().replace('source = "a"', 'source = "b"')
                              .replace("sequence = 1", "sequence = 2").replace("nine", "ten"))
        plan = json.loads(run(pub, *args, "--dry-run"))
        diff = plan["preview"]
        if seq == 2:
            require(list(diff["changed"]) == ["news/market.html"] and
                    list(diff["removed"]) == ["news/map.html"] and not diff["added"],
                    "unexpected site changes")
        print("Preview", diff, flush=True)
        started = time.monotonic()
        run(pub, *args, "--execute", *(["--update"] if seq == 2 else []))
        require(read(7503) == seq, "unexpected release")
        print(f"Sequence {seq} verified after {time.monotonic()-started:.3f}s", flush=True)
        repeat = json.loads(run(pub, *args, "--execute"))
        require(repeat["preview"]["transfer"] == "none", "repeat sent")
    print("Majakka", (pub/".yhteys/discovery/lab.json").read_text(), flush=True)
    (work/"ready").touch()
    until = time.monotonic()+20
    while not (work/"stopped").exists():
        require(time.monotonic() < until, "publisher shutdown deadline")
        time.sleep(.1)
    lab = Lab(work)
    lab.require_down(2)
    require(read(7503) == 2, "cached reader failed")
    print("Cached reader passed after shutdown", flush=True)
    key = work/".berth/nodes/node-1/data/secrets/transport_keypair"
    public = X25519PrivateKey.from_private_bytes(bytes.fromhex(key.read_text())).public_key()
    lab.gateway = f"127.0.0.1:31001,{public.public_bytes_raw().hex()}"
    try:
        lab.start(4, accept_inbound=True)
        config.write_text(config.read_text().replace("7503", "7504"))
        require(read(7504) == 2, "cold reader failed")
        print("Fresh reader passed after shutdown", flush=True)
    finally:
        lab.close()


def main():
    os.umask(0o077)
    with tempfile.TemporaryDirectory(prefix="placeville-") as tmp:
        work = Path(tmp)
        (work/"berth.toml").write_text(
            'schema_version = 1\n[project]\nname = "placeville"\n[network]\nnodes = 3\n')
        def berth(*args):
            sp.run(["berth", *args], cwd=work, check=True)
        try:
            berth("--version")
            berth("up", "--network-only")
            with sp.Popen(["berth", "exec", "--node", "node-3", "--", sys.executable,
                           "-B", Path(__file__).resolve(), CLI, work], cwd=work) as proc:
                while proc.poll() is None and not (work/"ready").exists():
                    time.sleep(.1)
                if (work/"ready").exists():
                    berth("fault", "crash", "--node", "node-2")
                    (work/"stopped").touch()
                require(proc.wait() == 0 and (work/"ready").exists(), "private proof failed")
        finally:
            berth("down")


if __name__ == "__main__":
    if len(sys.argv) == 2:
        main()
    else:
        proof(Path(sys.argv[2]))
