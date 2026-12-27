"""Prepare only. No registry, git, network or signing operations."""
import hashlib
from pathlib import Path
import subprocess
import sys
import tarfile
import tempfile
import tomllib

binary = Path(sys.argv[1]).resolve()
version = tomllib.loads(Path("Cargo.toml").read_text())["package"]["version"]
name = f"yhteys-{version}-x86_64-linux"
if version not in Path("CHANGELOG.md").read_text():
    raise SystemExit("missing release notes")
if subprocess.check_output([binary, "--version"], text=True).strip() != f"yhteys {version}":
    raise SystemExit("binary version mismatch")
with tempfile.TemporaryDirectory() as tmp:
    archive = Path(tmp)/(name + ".tar")
    with tarfile.open(archive, "w") as tar:
        for path in (binary, Path("LICENSE"), Path("README.md"), Path("CHANGELOG.md")):
            info = tar.gettarinfo(str(path), f"{name}/{path.name}")
            info.uid = info.gid = info.mtime = 0
            info.uname = info.gname = ""
            info.mode = 0o755 if path == binary else 0o644
            with path.open("rb") as src:
                tar.addfile(info, src)
    with tarfile.open(archive) as tar:
        if tar.extractfile(f"{name}/yhteys").read() != binary.read_bytes():
            raise SystemExit("archive verification failed")
    data = archive.read_bytes()
    checksum = hashlib.sha256(data).hexdigest() + "  " + archive.name
    print(checksum)
    if "--check" not in sys.argv:
        dest = Path("dist")/name
        dest.mkdir(parents=True, exist_ok=False)
        (dest/archive.name).write_bytes(data)
        (dest/"SHA256SUMS").write_text(checksum+"\n")
