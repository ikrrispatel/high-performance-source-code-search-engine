"""Local end-to-end check using only this repository's own source."""

import json
import os
import subprocess
import tempfile
from pathlib import Path

subprocess.run(["cargo", "build", "--locked", "--quiet"], check=True)
exe = Path(os.getenv("CARGO_TARGET_DIR", "target")) / "debug" / "siftline"
with tempfile.TemporaryDirectory() as tmp:

    def run(*args):
        return json.loads(
            subprocess.check_output([exe, "--index", Path(tmp) / "index", *args])
        )

    built = run("index", "src")
    hits = run("search", "symbol:Engine AND lang:rust")
    if not (
        built["files"] >= 10
        and hits["total"] == 1
        and hits["hits"][0]["path"] == "service.rs"
    ):
        raise SystemExit("unexpected indexed definition")
    if run("update", "src")["indexed"] != 0 or not run("verify")["verified"]:
        raise SystemExit("refresh invariant failed")
    print("PASS indexed definition, idempotent update and verification")
