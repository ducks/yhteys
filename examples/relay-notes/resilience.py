"""Cold-reader test for a disposable, loopback-only Freenet network."""
import argparse
import hashlib
import http.client
import json
import os
from pathlib import Path
import re
import shutil
import socket
import subprocess as sp
import tempfile
import time
import tomllib

from cryptography.hazmat.primitives.asymmetric.x25519 import X25519PrivateKey

ROOT = Path(__file__).resolve().parent
CLI = ROOT/"target/debug/yhteys"
BUILDER = ROOT/"target/debug/yhteys-test"
HOST = "127.0.0.1"


def api(i):
    return 7500 + i


def udp(i):
    return 31000 + i


def require(condition, message):
    if not condition:
        raise RuntimeError(message)


def env(folder):
    return dict(PATH=os.environ["PATH"], HOME=str(folder), TMPDIR=str(folder),
                XDG_CONFIG_HOME=str(folder/"config"), XDG_CACHE_HOME=str(folder/"cache"),
                XDG_DATA_HOME=str(folder/"data"))


def run(folder, *args, timeout=45):
    result = sp.run(args, cwd=folder, env=env(folder), text=True, capture_output=True, timeout=timeout)
    if result.returncode:
        # Never relay raw tool output, which may include tokens or credentials.
        raise RuntimeError(f"{Path(args[0]).name} {args[1]} exited {result.returncode}")
    return result.stdout.strip()


class Lab:
    def __init__(self, work):
        self.work = work
        self.nodes = {}
        self.started = time.monotonic()

    def record(self, message):
        print(f"{time.monotonic()-self.started:6.1f}s  {message}", flush=True)

    def home(self, i):
        return self.work/f"node-{i}"

    def diagnostics(self, i):
        return run(self.home(i), "fdev", "-p", str(api(i)), "network", "diagnostics", timeout=3)

    def start(self, i, restart=False, join_timeout=25, *, accept_inbound=False):
        base = self.home(i)
        if restart:
            require(i == 2 and not self.nodes, "only restart the last survivor")
            (base/"config/config.toml").unlink(missing_ok=True)
        else:
            base.mkdir()  # fail if any state, even an empty directory, already exists
        args = ["freenet", "network", "--network-address", HOST, "--public-network-address", HOST,
                "--ws-api-address", HOST, "--skip-load-from-network", "--disable-auto-update",
                "--telemetry-enabled=false", "--otel-telemetry-enabled=false",
                "--shutdown-drain-secs", "1", "--transport-quic", "off",
                "--network-port", str(udp(i)), "--public-network-port", str(udp(i)),
                "--ws-api-port", str(api(i))]
        for name in ("config", "data", "log"):
            (base/name).mkdir(exist_ok=restart)
            args.extend([f"--{name}-dir", str(base/name)])
        if i == 2 or accept_inbound:
            args.append("--is-gateway")
        if i != 2:
            args.extend(["--gateway", self.gateway])
        with (base/"startup.log").open("wb") as log:
            self.nodes[i] = sp.Popen(args, cwd=base, env=env(base), stdout=log, stderr=log)
        deadline = time.monotonic() + join_timeout
        while time.monotonic() < deadline:
            require(self.nodes[i].poll() is None, f"node-{i} exited at startup")
            try:
                status = self.diagnostics(i)
            except (RuntimeError, sp.TimeoutExpired):
                time.sleep(.2)
                continue
            if i == 2:
                # Same public bootstrap address as Berth's gateway() helper.
                secret = (base/"data/secrets/transport_keypair").read_text().strip()
                public = X25519PrivateKey.from_private_bytes(bytes.fromhex(secret)).public_key()
                self.gateway = f"{HOST}:{udp(i)},{public.public_bytes_raw().hex()}"
            elif not re.search(r"Active connections: [1-9]", status):
                time.sleep(.2)
                continue
            state = "restarted from disk" if restart else "started with empty storage"
            role = "gateway" if i == 2 or accept_inbound else "peer"
            self.record(f"node-{i} {state} on {api(i)} ({role})")
            return
        raise RuntimeError(f"node-{i} failed to join")

    def stop(self, i):
        proc = self.nodes.pop(i)
        require(proc.poll() is None, f"node-{i} unexpectedly exited")
        proc.kill()
        proc.wait(timeout=5)
        self.require_down(i)
        if i != 2:
            # Only temporary node storage belonging to the current run.
            shutil.rmtree(self.home(i))
        self.record(f"node-{i} killed, API closed")

    def require_down(self, i):
        with socket.socket() as s:
            s.settimeout(1)
            require(i not in self.nodes and s.connect_ex((HOST, api(i))) != 0, f"node-{i} still up")

    def close(self):
        for proc in self.nodes.values():
            proc.kill()
            proc.wait()

    def prepare(self):
        self.pub = self.work/"publisher"
        self.pub.mkdir()
        shutil.copytree(ROOT/"posts", self.pub/"posts")
        for name in ("blog.toml", "theme.css"):
            shutil.copyfile(ROOT/name, self.pub/name)
        run(self.pub, BUILDER)
        self.build = self.pub/"build"
        self.did = run(self.build, CLI, "identity", "init")
        run(self.build, "fdev", "website", "init", "lab")
        self.contract = dict(line.split() for line in run(self.build, "fdev", "website", "list").splitlines())["lab"]
        self.record(f"website contract {self.contract}")
        self.record(f"Yhteys publisher {self.did}")

    def publish(self, node, update=False):
        config = self.build/"yhteys.toml"
        if update:
            first = self.manifest["release"]["entries"][0]["payload"]
            blog = self.pub/"blog.toml"
            text, n = re.subn(r"(?m)^sequence\s*=\s*\d+\s*$", f"sequence = {self.sequence+1}", blog.read_text())
            require(n == 1, "could not advance test sequence")
            blog.write_text(text)
            for file in (self.pub/"posts").glob("*.md"):
                meta, body = file.read_text().removeprefix("+++\n").split("\n+++\n", 1)
                if tomllib.loads(meta)["id"] == first["id"]:
                    meta, n = re.subn(r"(?m)^summary\s*=.*$", 'summary = "Signed second edition of the private resilience test."', meta)
                    require(n == 1, "could not change test summary")
                    file.write_text("+++\n"+meta+"\n+++\n"+body+"\nSecond edition, verified on a new peer.\n")
                    break
            run(self.pub, BUILDER)
        config.write_text(f"gateway_port = {api(node)}\n"+config.read_text()+f'''
[[targets]]
name = "lab"
key = "lab"
contract = "{self.contract}"
''')
        plan = json.loads(run(self.build, CLI, "publish", "--target", "lab", "--execute",
                              *(["--update"] if update else [])))
        self.stage = self.build/plan["stage"]
        self.manifest = json.loads((self.stage/"yhteys.json").read_text())
        release = self.manifest["release"]
        if update:
            changed = release["entries"][0]
            require(changed["payload"]["id"] == first["id"] and changed["revision"] != self.revision
                    and release["sequence"] == self.sequence + 1, "missing signed update")
        self.revision = release["entries"][0]["revision"]
        self.sequence = release["sequence"]
        self.pid = release["origin"]["publication"]
        self.record(f"node-{node} published sequence {self.sequence}, first revision {self.revision}")

    def read(self, i):
        reader = self.work/f"reader-{i}"
        reader.mkdir()
        (reader/"yhteys.toml").write_text(f'''version = 0
gateway_port = {api(i)}
[[peers]]
name = "journal"
origin = {{ publisher = "{self.did}", publication = "{self.pid}" }}
endpoint = {{ transport = "freenet", contract = "{self.contract}" }}
''')
        run(reader, CLI, "sync", timeout=25)
        digests = {}
        for file in sorted(self.stage.iterdir()):
            conn = http.client.HTTPConnection(HOST, api(i), timeout=10)
            try:
                conn.request("GET", f"/v1/contract/web/{self.contract}/{file.name}")
                response = conn.getresponse()
                body = response.read(1_048_577)
                require(response.status == 200 and body == file.read_bytes(),
                        f"node-{i} {file.name} mismatch, HTTP {response.status}")
                digests[file.name] = hashlib.sha256(body).hexdigest()
            finally:
                conn.close()
        self.record(f"node-{i} verified sequence {self.sequence}, {len(digests)} exact files, manifest {digests['yhteys.json']}")

    def cold(self, i):
        self.require_down(1)
        if self.sequence > self.initial_sequence:
            self.require_down(6)
        before = sorted(self.nodes)
        for j in before:
            require(self.nodes[j].poll() is None, f"survivor {j} stopped")
        self.record(f"survivors before cold read {before}")
        self.join_after_crash(i, 90 if before == [2] else 25)
        self.read(i)
        self.require_down(1)

    def join_after_crash(self, i, timeout=25):
        # In the continuous lab the bootstrap peer can still route joins
        # toward dead neighbors. Permit inbound connections on new nodes
        # inside the isolated namespace. They still bootstrap only via node 2.
        self.start(i, join_timeout=timeout, accept_inbound=self.mode == "continuous")

    def reset(self, reboot):
        if reboot:
            self.stop(2)
            self.start(2, restart=True)
        else:
            status = self.diagnostics(2)
            count = re.search(r"Active connections: (\d+)", status)
            if count:
                self.record(f"node-2 reports {count[1]} connections after other nodes exited")

    def test(self, mode):
        self.mode = mode
        self.record(mode)
        reboot = mode == "restart"
        self.start(2)
        survivor = self.nodes[2]
        self.start(1)
        self.start(3)
        self.prepare()
        self.publish(1)
        self.initial_sequence = self.sequence
        time.sleep(5)
        self.stop(1)
        if mode == "direct":
            self.stop(3)
            self.read(2)
            self.record("PASS: node 2 served the first read alone")
            return
        self.cold(4)
        self.stop(4)
        self.stop(3)
        self.reset(reboot)
        self.cold(5)
        # Rejoin from another empty node, using the same publisher and website keys.
        self.join_after_crash(6)
        self.publish(6, update=True)
        time.sleep(5)
        self.stop(6)
        self.cold(7)
        self.stop(7)
        self.stop(5)
        self.reset(reboot)
        self.cold(8)
        if not reboot:
            require(self.nodes[2] is survivor and survivor.poll() is None,
                    "original bootstrap node did not survive")
            self.record("node-2 remained running throughout")
        self.record("PASS: both signed releases survived publisher shutdown")


def main():
    parser = argparse.ArgumentParser()
    modes = parser.add_mutually_exclusive_group()
    modes.add_argument("--continuous", dest="mode", action="store_const", const="continuous",
                       help="leave node 2 running during other crashes")
    modes.add_argument("--ordinary", dest="mode", action="store_const", const="ordinary",
                       help="control: continuous test with ordinary joining peers")
    modes.add_argument("--direct", dest="mode", action="store_const", const="direct",
                       help="check the first release on the sole surviving node directly")
    parser.set_defaults(mode="restart")
    args = parser.parse_args()
    require(socket.if_nameindex() == [(1, "lo")] and "UP" not in json.loads(
                sp.check_output(["ip", "-json", "link", "show", "lo"]))[0]["flags"],
            "run via make resilience in a new network namespace")
    sp.run(["ip","link","set","lo","up"],check=True)
    os.umask(0o077)
    with tempfile.TemporaryDirectory(prefix="relay-resilience-") as tmp:
        lab = Lab(Path(tmp))
        try:
            lab.record(run(lab.work,"freenet","--version").splitlines()[0])
            lab.record(run(lab.work,"fdev","--version"))
            lab.test(args.mode)
        finally:
            lab.close()


if __name__ == "__main__":
    main()
