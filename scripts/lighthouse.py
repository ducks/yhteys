"""Check the fixed public Lighthouse vectors independently of a publisher workspace."""

import json
import subprocess
import sys
from pathlib import Path

FIXTURES = Path(__file__).resolve().parents[1] / "specs/lighthouse"


def check(cli, root):
    expected = json.loads((root / "observed.json").read_text())
    for phase, row in expected.items():
        folder = root / phase
        result = json.loads(
            subprocess.check_output(
                [
                    cli,
                    "verify-inventory",
                    folder,
                    "--publisher",
                    row["origin"]["publisher"],
                    "--publication",
                    "placeville",
                ]
            )
        )
        (entry,) = result["entries"]
        record = json.loads((root / f"majakka-{phase}.json").read_text())
        manifest = json.loads((folder / "yhteys.json").read_text())
        (signed,) = manifest["release"]["entries"]
        if not (
            entry["id"] == "flood-1"
            and row["logical_id"] == "placeville/flood-1"
            and result["origin"] == row["origin"]
            and result["sequence"] == row["sequence"]
            and result["content_sha256"] == row["content_sha256"]
            and result["verification"] == "content-verified"
            and entry["sha256"] == row["asset_sha256"]
            and entry["revision"] == row["revision"]
            and record["version"] == 1
            and record["manifest"] == manifest
            and record["publisher"] == row["origin"]["publisher"]
            and record["title"] == signed["payload"]["title"]
            and record["contract"] == row["location"]["contract"]
            and record["path"] == entry["path"] == row["location"]["path"]
        ):
            raise ValueError(f"unexpected fixture {phase}")
        print(
            json.dumps(
                dict(result, location=row["location"], logical_id=row["logical_id"])
            )
        )


if __name__ == "__main__":
    check(sys.argv[1], FIXTURES)
