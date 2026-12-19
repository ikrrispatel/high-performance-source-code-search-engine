"""Independently check both prepared scales, including labeled navigation targets."""

import hashlib
import json
import sys
from pathlib import Path

if not __debug__:
    raise SystemExit("Run with Python assertions enabled")

root = Path(sys.argv[1])
metadata = json.loads(Path("reports/corpus.json").read_text())
for scale, sources in [("small", metadata[:4]), ("large", metadata)]:
    total = 0
    for repo in sources:
        data_root = root / scale / repo["url"].split("/")[-1]
        files = sorted(
            (p for p in data_root.rglob("*") if p.is_file()),
            key=lambda p: str(p.relative_to(data_root)),
        )
        assert len(files) == repo["files"]
        assert sum(p.stat().st_size for p in files) == repo["bytes"]
        total += len(files)
        digest = hashlib.sha256()
        for file in files:
            digest.update(
                file.relative_to(data_root).as_posix().encode()
                + b"\0"
                + hashlib.sha256(file.read_bytes()).digest()
            )
        assert digest.hexdigest() == repo["sha256"], repo["url"]
    print(
        scale, total, sum(r["lines"] for r in sources), sum(r["bytes"] for r in sources)
    )
labels = json.loads(Path("experiments/labels.json").read_text())
for term, paths in labels.items():
    assert paths and all(term in (root / "small" / p).read_text() for p in paths)
print(len(labels), "queries")
