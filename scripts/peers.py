"""Run the live proof with a private Freenet network managed by Berth."""
import json
from pathlib import Path
import subprocess
import sys
import tempfile


def main():
    script = Path(__file__).with_name("demo.py").resolve()
    binary = Path(sys.argv[1]).resolve()
    with tempfile.TemporaryDirectory(prefix="yhteys-lab-") as lab:
        def berth(*args, capture=False):
            return subprocess.run(["berth", *args], cwd=lab, check=True,
                                  stdout=subprocess.PIPE if capture else None, text=True).stdout

        berth("--version")
        Path(lab, "berth.toml").write_text(
            'schema_version = 1\n[project]\nname = "yhteys"\n[network]\nnodes = 3\n'
        )
        work = tempfile.mkdtemp(prefix="yhteys-peers-")
        try:
            berth("up", "--network-only")
            state = json.loads(berth("ps", "--json", capture=True))
            ports = {n["name"]: n["api"] for n in state["nodes"] if n["peers"] and not n["error"]}
            if state["status"] != "running" or len(set(ports.values())) != 3:
                raise RuntimeError("expected three connected peers")
            berth("exec", "--node", "node-3", "--", sys.executable, str(script),
                  str(binary), "--peers", work, str(ports["node-1"]), str(ports["node-2"]))
        finally:
            berth("down")
    # Run the same deterministic build with no active network interfaces.
    subprocess.run(["unshare", "-Urn", sys.executable, script, binary,
                    "--offline", work], check=True)


if __name__ == "__main__":
    main()
