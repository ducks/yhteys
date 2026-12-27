"""Synthetic TLS origin, plus either an explicitly mocked gateway or isolated Freenet."""
import contextlib
import functools
import hashlib
import http.client
import http.server
import json
import os
from pathlib import Path
import shutil
import socket
import ssl
import subprocess as sp
import sys
import tempfile
import threading
import time

ROOT = Path(__file__).resolve().parents[1]
BIN = Path(sys.argv[1]).resolve()
MODE = sys.argv[2] if len(sys.argv) > 2 else "--mock"
LIVE = MODE != "--mock"
WORK = Path(sys.argv[3]) if MODE in ("--peers", "--offline") else Path(tempfile.mkdtemp(prefix="yhteys-demo-"))
ART, LAB, HUB = (WORK / n for n in ("art", "research", "aggregator"))


def run(*args, cwd=WORK, fail=False):
    p = sp.run(args, cwd=cwd, capture_output=True, text=True, timeout=50)
    if (p.returncode != 0) != fail:
        raise RuntimeError(f"{args[0]} {args[1]} exit {p.returncode}: {p.stderr}")
    if p.stderr and not fail and args[0] != "openssl":
        print(p.stderr.strip())
    return p.stdout.strip()


def cli(site, *args, **kwargs):
    return run(BIN, *args, cwd=site, **kwargs)


class Silent(http.server.SimpleHTTPRequestHandler):
    def log_message(self, *args):
        pass


@contextlib.contextmanager
def serve(folder, tls=False):
    handler = functools.partial(Silent, directory=folder)
    with http.server.ThreadingHTTPServer(("127.0.0.1", 0), handler) as server:
        if tls:
            ctx = ssl.SSLContext(ssl.PROTOCOL_TLS_SERVER)
            ctx.load_cert_chain(WORK / "server.pem", WORK / "server.key")
            server.socket = ctx.wrap_socket(server.socket, server_side=True)
        thread = threading.Thread(target=server.serve_forever, daemon=True)
        thread.start()
        try:
            yield server.server_port
        finally:
            server.shutdown()
            thread.join()


@contextlib.contextmanager
def gateway():
    if not LIVE:
        with serve(WORK / "mock") as port:
            yield port
        return
    # The live Make target starts a fresh network namespace with only lo.
    if socket.if_nameindex() != [(1, "lo")]:
        raise RuntimeError("use make demo-freenet inside a new network namespace")
    if MODE == "--peers":
        yield int(os.environ["BERTH_API_PORT"])
        return
    run("ip", "link", "set", "lo", "up")
    print(run("freenet", "--version"), run("fdev", "--version"))
    with (WORK / "node.log").open("w") as log:
        proc = sp.Popen(["freenet", "local"], stdout=log, stderr=log, cwd=WORK)
        try:
            for _ in range(100):
                if proc.poll() is not None:
                    raise RuntimeError("node stopped, inspect private node.log")
                try:
                    socket.create_connection(("127.0.0.1", 7509), .2).close()
                    break
                except OSError:
                    time.sleep(.1)
            else:
                raise TimeoutError("local node did not start")
            yield 7509
        finally:
            proc.terminate()
            proc.wait(15)


def publish(site, target, update=False):
    args = ["publish", "--target", target]
    mock = target == "native" and not LIVE
    plan = json.loads(cli(site, *args, "--dry-run" if mock else "--execute",
                          *(["--update"] if update else [])))
    tree = site / plan["stage"]
    if mock:
        dest = WORK / "mock/v1/contract/web" / plan["contract"]
        shutil.copytree(tree, dest, dirs_exist_ok=True)
    return tree


def digest(path):
    return {str(f.relative_to(path)): hashlib.sha256(f.read_bytes()).hexdigest()
            for f in path.rglob("*") if f.is_file()}


def peer(name, pub, pid, endpoint):
    return f'''[[peers]]
name = "{name}"
origin = {{ publisher = "{pub}", publication = "{pid}" }}
endpoint = {{ {endpoint} }}
'''


def build():
    cli(HUB, "collections", "build", "--offline")
    return json.loads((HUB / "dist-data/collections/everything.json").read_text())["items"]


def check_site(conn, prefix, site):
    try:
        for path in (site/"site").iterdir():
            conn.request("GET", prefix + path.name)
            response = conn.getresponse()
            body = response.read(1_048_576)
            assert response.status == 200
            if path.suffix == ".css":
                assert body == path.read_bytes()
            else:
                assert path.read_text().split("<h1>")[1].split("</h1>")[0].encode() in body
    finally:
        conn.close()


def demo(port):
    publishers = [int(p) for p in sys.argv[4:]] if MODE == "--peers" else [port, port]
    if MODE == "--peers":
        assert len(set([port, *publishers])) == 3
        print("Publisher ports", publishers, "reader port", port, flush=True)
    sites = {}
    for i, site in enumerate((ART, LAB)):
        alias = "test-" + site.name
        did = cli(site, "identity", "init")
        if LIVE:
            run("fdev", "website", "init", alias)
            contract = dict(line.split() for line in run("fdev", "website", "list").splitlines())[alias]
        else:
            contract = "1" * 31 + str(i+2)
        cfg = site / "yhteys.toml"
        cfg.write_text(f'gateway_port = {publishers[i]}\n' + cfg.read_text() +
                       f'\n[[targets]]\nname = "native"\nkey = "{alias}"\ncontract = "{contract}"\n')
        sites[site] = (did, contract)
        publish(site, "native")
    a, ca = sites[ART]
    b, cb = sites[LAB]
    print("Art", ca, "Research", cb)
    web = publish(ART, "web")
    with serve(web, True) as https:
        cfg = f'''version = 0
loopback = true
test_ca = "../ca.pem"
gateway_port = {port}
[[collections]]
name = "everything"
sources = ["web", "kiln", "notes"]
limit = 30
'''
        cfg += peer("web", a, "a17", f'transport="https", host="art.test", port={https}, ip="127.0.0.1"')
        cfg += peer("kiln", a, "a17", f'transport="freenet", contract="{ca}"')
        cfg += peer("notes", b, "r44", f'transport="freenet", contract="{cb}"')
        (HUB / "yhteys.toml").write_text(cfg)
        concurrent = [sp.Popen([BIN,"sync"],cwd=HUB) for _ in range(2)]
        for child in concurrent:
            assert child.wait(70) == 0
        for site, contract in [(ART, ca), (LAB, cb)]:
            check_site(http.client.HTTPConnection("127.0.0.1", port, timeout=5),
                       f"/v1/contract/web/{contract}/", site)
        ctx = ssl.create_default_context(cafile=str(WORK/"ca.pem"))
        tls = http.client.HTTPSConnection("127.0.0.1", https, context=ctx, timeout=5)
        check_site(tls, "/", ART)
        lab, art = build()
        assert lab["origin"]["publisher"] == b and art["origin"]["publisher"] == a
        assert [v["transport"] for v in art["locations"]] == ["https", "freenet"]
        assert lab["locations"] == [dict(transport="freenet", contract=cb, path="index.html")]
        old = art["revision"]
        print("Two publications, three locations. Art v1", old)
    fallback = json.loads(cli(HUB, "resolve", a, "a17", "o93"))
    assert fallback["locator"]["contract"] == ca and fallback["revision"] == old
    print("HTTPS stopped, fallback verified")
    time.sleep(1.1)
    for path in (ART / "yhteys.toml", ART / "site/index.html"):
        path.write_text(path.read_text().replace("sequence = 1", "sequence = 2")
                        .replace("exposed clay.", "exposed red clay."))
    stage = publish(ART, "native", True)
    expected = json.loads((stage / "yhteys.json").read_text())["release"]["entries"][0]["revision"]
    assert old != expected
    # The manifest and claimed pin must both be checked.
    verify = ["manifest", "verify", "altered.json", "--publication", "a17", "--publisher"]
    for case in ("payload", "signature", "publisher"):
        bad = json.loads((stage/"yhteys.json").read_text())
        if case == "payload":
            bad["release"]["entries"][0]["payload"]["title"] += "!"
        elif case == "signature":
            bad["signature"] = "00" * 64
        (HUB/"altered.json").write_text(json.dumps(bad))
        cli(HUB, *verify, b if case == "publisher" else a, fail=True)
    latest = json.loads(cli(HUB, "resolve", a, "a17", "o93"))
    assert latest["revision"] == expected and latest["locator"]["contract"] == ca
    check_site(http.client.HTTPConnection("127.0.0.1", port, timeout=5),
               f"/v1/contract/web/{ca}/", ART)
    print("Stable contract, verified art v2", expected)
    with serve(web, True) as new_port:
        stale = cfg.replace(f"port={https},", f"port={new_port},")
        (HUB / "yhteys.toml").write_text(stale)
        p = sp.run([BIN, "sync"], cwd=HUB, capture_output=True, text=True, timeout=40)
        assert p.returncode == 1 and "rollback rejected" in p.stderr, p.stderr
        assert len(build()[1]["locations"]) == 1
    # Restore HTTPS at the same logical origin with a new ephemeral port.
    with serve(publish(ART, "web"), True) as new_port:
        (HUB / "yhteys.toml").write_text(cfg.replace(f"port={https},", f"port={new_port},"))
        cli(HUB, "sync")
        assert len(build()[1]["locations"]) == 2


def main():
    if not __debug__:
        raise RuntimeError("demo requires Python assertions")
    if MODE == "--offline":
        offline()
        return
    print("LIVE isolated Freenet" if LIVE else "MOCK Freenet gateway (no Freenet proof)", WORK, flush=True)
    os.environ.update(HOME=str(WORK), XDG_CONFIG_HOME=str(WORK/"config"),
                      XDG_DATA_HOME=str(WORK/"data"), XDG_CACHE_HOME=str(WORK/"cache"))
    for site in (ART, LAB, HUB):
        shutil.copytree(ROOT/"examples"/site.name, site)
    run("openssl","req","-x509","-newkey","rsa:2048","-nodes","-days","1","-subj","/CN=Test",
        "-keyout","ca.key","-out","ca.pem","-addext","basicConstraints=critical,CA:TRUE","-addext","keyUsage=critical,keyCertSign,cRLSign","-addext","subjectKeyIdentifier=hash")
    run("openssl","req","-new","-newkey","rsa:2048","-nodes","-subj","/CN=art.test",
        "-keyout","server.key","-out","server.csr")
    (WORK/"ext").write_text("subjectAltName=DNS:art.test,IP:127.0.0.1\nbasicConstraints=CA:FALSE\nauthorityKeyIdentifier=keyid:always\nsubjectKeyIdentifier=hash\n")
    run("openssl","x509","-req","-in","server.csr","-CA","ca.pem","-CAkey","ca.key",
        "-days","1","-extfile","ext","-out","server.pem")
    with gateway() as port:
        demo(port)
    if MODE == "--peers":
        return
    if LIVE:
        run("ip","link","set","lo","down")
    offline()


def offline():
    out = HUB/"dist-data"
    out.rename(HUB/"online-snapshot")
    assert len(build()[1]["locations"]) == 2
    before = digest(out)
    out.rename(HUB/"first-offline-snapshot")
    build()
    assert before == digest(out) == digest(HUB/"online-snapshot")
    cli(HUB, "collections", "build", "--offline", "--locked")
    lock = out/"lock.json"
    original = lock.read_bytes()
    lock.write_bytes(b"{}")
    cli(HUB, "collections", "build", "--offline", "--locked", fail=True)
    lock.write_bytes(original)
    run(sys.executable, "render.py", cwd=HUB)
    html = (HUB/"index.html").read_text()
    assert all(v in html for v in ("Kiln Index","Signal Notebook","exposed red clay","Freenet"))
    print("Offline hashes match", before)
    print("Rendered", HUB/"index.html")
    if not LIVE:
        cli(HUB,"sync",fail=True)
        cli(HUB,"collections","build","--offline",fail=True)
        cli(HUB,"collections","build","--offline","--allow-stale","--locked")
        assert before == digest(out)


if __name__ == "__main__":
    main()
