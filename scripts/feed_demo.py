"""Three synthetic publishers and a sandboxed static reader in disposable Berth."""

import hashlib
import json
import os
import shutil
import socket
import subprocess as sp
import sys
import tempfile
import time
from pathlib import Path

EXAMPLES = Path(__file__).resolve().parents[1] / "examples/feed"
NAMES = ("placeville", "void", "moist")


def revision_b(pub):
    config = pub / "yhteys.toml"
    config.write_text(
        config.read_text()
        .replace('source = "a"', 'source = "b"')
        .replace("sequence = 1", "sequence = 2")
        .replace("bridge closed", "bridge reopened")
        .replace(
            "is closed. Use the hill road.", "has reopened. The hill road remains open."
        )
    )


def peer(name, did, contract):
    return f'''[[peers]]
name = "{name}"
origin = {{ publisher = "{did}", publication = "{name}" }}
endpoint = {{ transport = "freenet", contract = "{contract}" }}
'''


def run(cwd, *cmd, code=0):
    env = {
        "PATH": os.environ["PATH"],
        "HOME": str(cwd),
        "XDG_CONFIG_HOME": str(cwd / "config"),
        "XDG_DATA_HOME": str(cwd / "data"),
        "XDG_CACHE_HOME": str(cwd / "cache"),
    }
    p = sp.run(
        cmd, cwd=cwd, env=env, capture_output=True, text=True, check=False, timeout=100
    )
    if p.returncode != code:
        raise RuntimeError(
            f"{cmd[0]} returned {p.returncode}: {p.stderr if 'fdev' not in cmd else ''}"
        )
    return p.stdout.strip()


def reader(cli, folder, *args, offline=False, code=0):
    isolation = ["unshare", "-Urn"] if offline else []
    mounts = []
    for path in ("/usr/lib", "/usr/lib64", "/lib", "/lib64", "/nix/store"):
        if Path(path).exists():
            mounts.extend(["--ro-bind", path, path])
    return run(
        folder,
        *isolation,
        "bwrap",
        "--unshare-pid",
        "--dev",
        "/dev",
        *mounts,
        "--ro-bind",
        cli,
        "/cli",
        "--bind",
        folder,
        "/reader",
        "--chdir",
        "/reader",
        "/cli",
        "feed",
        *args,
        code=code,
    )


def hashes(folder):
    return {
        p.name: hashlib.sha256(p.read_bytes()).hexdigest()
        for p in sorted((folder / "dist-feed").iterdir())
    }


def publish(cli, pub, update=False):
    args = ["publish", "--target", "lab", "--execute"]
    plan = json.loads(run(pub, cli, *args, *(["--update"] if update else [])))
    assert plan["status"] == "submitted"
    until = time.monotonic() + 35
    while True:
        try:
            run(pub, cli, "verify-delivery", "--target", "lab")
            return
        except RuntimeError:
            if time.monotonic() >= until:
                raise
            time.sleep(0.4)


def online(cli, lab, phase):
    if socket.if_nameindex() != [(1, "lo")]:
        raise RuntimeError("requires private Berth namespace")
    hub = lab / "reader"
    if phase == "a":
        hub.mkdir()
        config = "version = 0\ngateway_port = 7501\n"
        for name in NAMES:
            pub = shutil.copytree(EXAMPLES / name, lab / name)
            did = run(pub, cli, "identity", "init")
            run(pub, "fdev", "website", "init", name)
            contract = dict(
                line.split()
                for line in run(pub, "fdev", "website", "list").splitlines()
            )[name]
            config += peer(name, did, contract)
            toml = pub / "yhteys.toml"
            raw = toml.read_text()
            if name == "placeville":
                pin = did
            if name == "void":
                raw = raw.replace(
                    "related_to = []",
                    'related_to = [{ origin = { publisher = "'
                    + pin
                    + '", publication = "placeville" }, id = "flood-1" }]',
                )
            sender = 7503 if name == "moist" else 7502
            toml.write_text(
                f'gateway_port = {sender}\n{raw}\n[[targets]]\nname = "lab"\n'
                f'key = "{name}"\ncontract = "{contract}"\nreader_port = 7501\n'
            )
            publish(cli, pub)
        (hub / "yhteys.toml").write_text(config)
        for name in NAMES:
            reader(
                cli,
                hub,
                "follow",
                name,
                *(["--gateway-port", "7503"] if name == "moist" else []),
            )
    else:
        revision_b(lab / "placeville")
        publish(cli, lab / "placeville", True)
        (lab / "ready").touch()
        deadline = time.monotonic() + 30
        while not (lab / "stopped").exists():
            if time.monotonic() > deadline:
                raise RuntimeError("gateway shutdown timed out")
            time.sleep(0.1)
    out = reader(cli, hub, "sync", code=0 if phase == "a" else 1)
    print(out, flush=True)
    reader(cli, hub, "build", "--offline")
    feed = json.loads((hub / "dist-feed/feed.json").read_text())
    rows = {row["source"]: row for row in feed["items"]}
    assert set(rows) == set(NAMES) and all(
        r["verification"] == "content-verified" for r in rows.values()
    )
    assert rows["placeville"]["logical_id"] == "placeville/flood-1"
    assert "href='#item-" in (hub / "dist-feed/index.html").read_text()
    cache = json.loads((hub / ".yhteys/feed.json").read_text())
    head = cache["placeville"]["active"]
    files = head["inventory"]["inventory"]["files"]
    assert ("news/detour.html" in files) == (phase == "a")
    assert ("closed" if phase == "a" else "reopened") in (
        hub / ".yhteys/blobs" / files["news/flood.html"]
    ).read_text()
    if phase == "b":
        old = json.loads((lab / "a.json").read_text())
        assert rows["void"] == old["void"] and rows["moist"] == dict(
            old["moist"], status="stale"
        )
        assert (
            rows["placeville"]["sequence"] == 2
            and rows["placeville"]["status"] == "current"
        )
        assert "stale" in (hub / "dist-feed/index.html").read_text()
    else:
        (lab / "a.json").write_text(json.dumps(rows))
    print("Observed", json.dumps(rows["placeville"]), flush=True)
    # Only public, reader-verified bytes cross this fixture boundary.
    dest = lab / "handoff" / phase
    dest.mkdir(parents=True)
    report = dest.parent / "observed.json"
    observed = json.loads(report.read_text()) if report.exists() else {}
    observed[phase] = {
        k: rows["placeville"][k]
        for k in (
            "logical_id",
            "origin",
            "location",
            "sequence",
            "revision",
            "content_sha256",
            "asset_sha256",
        )
    }
    report.write_text(json.dumps(observed, indent=2) + "\n")
    for path, digest in files.items():
        (dest / path).parent.mkdir(parents=True, exist_ok=True)
        shutil.copyfile(hub / ".yhteys/blobs" / digest, dest / path)
    for key, filename in [("manifest", "yhteys.json"), ("inventory", "inventory.json")]:
        (dest / filename).write_text(
            json.dumps(
                head[key], sort_keys=True, separators=(",", ":"), ensure_ascii=False
            )
        )
    record = json.loads((lab / "placeville/.yhteys/discovery/lab.json").read_text())
    assert (
        record["manifest"] == head["manifest"]
        and record["contract"] == head["peer"]["endpoint"]["contract"]
    )
    (dest.parent / f"majakka-{phase}.json").write_text(
        json.dumps(record, indent=2, ensure_ascii=False) + "\n"
    )


def main(cli):
    with tempfile.TemporaryDirectory(prefix="yhteys-feed-") as tmp:
        lab = Path(tmp)
        (lab / "berth.toml").write_text(
            'schema_version = 1\n[project]\nname = "exchange"\n[network]\nnodes = 3\n'
        )

        def berth(*args):
            sp.run(["berth", *args], cwd=lab, check=True)

        try:
            berth("up", "--network-only")
            with sp.Popen(
                [
                    "berth",
                    "exec",
                    "--node",
                    "node-1",
                    "--",
                    sys.executable,
                    "-B",
                    Path(__file__).resolve(),
                    cli,
                    lab,
                    "online",
                ],
                cwd=lab,
            ) as proc:
                while proc.poll() is None and not (lab / "ready").exists():
                    time.sleep(0.1)
                if (lab / "ready").exists():
                    berth("fault", "crash", "--node", "node-3")
                    (lab / "stopped").touch()
                if proc.wait() != 0 or not (lab / "ready").exists():
                    raise RuntimeError("private feed proof failed")
        finally:
            berth("down")
        hub = lab / "reader"
        expected = hashes(hub)
        (hub / "dist-feed").rename(hub / "first")
        reader(cli, hub, "build", "--offline", offline=True)
        assert hashes(hub) == expected
        print("Network disabled, hashes match", expected)
        from lighthouse import check

        check(cli, lab / "handoff")
        if len(sys.argv) == 3:
            shutil.copytree(lab / "handoff", sys.argv[2])


if __name__ == "__main__":
    os.umask(0o077)
    binary = Path(sys.argv[1]).resolve()
    if len(sys.argv) == 4:
        for revision in ("a", "b"):
            online(binary, Path(sys.argv[2]), revision)
    else:
        main(binary)
