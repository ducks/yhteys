import json
import platform
import subprocess
import sys
import time
from pathlib import Path

fixture = Path("specs/v0/examples/art.json")
pin = json.loads(fixture.read_text())["release"]["origin"]
start = time.perf_counter()
for _ in range(20):
    result = subprocess.check_output([sys.argv[1], "manifest", "verify", fixture,
                                      "--publisher", pin["publisher"], "--publication", pin["publication"]])
    if result.strip() != b"verified sequence 1":
        raise RuntimeError("unexpected fixture result")
print(json.dumps(dict(host=platform.platform(), count=20, seconds=time.perf_counter()-start)))
