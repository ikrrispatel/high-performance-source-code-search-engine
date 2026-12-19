"""Run from repository root. Requires Python 3.11+, Unix, Cargo and ripgrep."""

import json
import math
import os
import platform
import shutil
import statistics
import subprocess
import sys
import tempfile
import time
from pathlib import Path

if not __debug__:
    raise SystemExit("Run with Python assertions enabled")

data = Path(sys.argv[1]).resolve()
bin_dir = Path(os.getenv("CARGO_TARGET_DIR", "target")).resolve() / "release"
exe = bin_dir / "siftline"


def call(*args):
    return json.loads(subprocess.check_output([str(x) for x in args]))


def timed(*args):
    start = time.perf_counter()
    with tempfile.TemporaryFile() as f:
        with subprocess.Popen(list(map(str, args)), stdout=f) as p:
            _, status, usage = os.wait4(p.pid, 0)
            p.returncode = os.waitstatus_to_exitcode(status)
            if p.returncode:
                raise RuntimeError(args[1:])
        wall = time.perf_counter() - start
        f.seek(0)
        result = json.load(f)
    rss = usage.ru_maxrss * (1 if sys.platform == "darwin" else 1024)
    return {
        "wall": wall,
        "cpu": (usage.ru_utime + usage.ru_stime) / wall,
        "peak_bytes": rss,
        "details": result,
    }


def space(path):
    return sum(p.stat().st_size for p in path.iterdir() if p.is_file())


def quant(xs):
    a = sorted(xs)
    return [a[math.ceil(len(xs) * p) - 1] for p in (0.5, 0.95, 0.99)]


def ranking(cmd):
    judgments = json.loads(Path("experiments/labels.json").read_text())
    scores = {}
    for rank in ("path", "frequency", "bm25", "code"):
        metrics = []
        for word, labels in judgments.items():
            hits = call(*cmd, "search", word, "--rank", rank, "--limit", 5)["hits"]
            rel = [int(h["path"] in labels) for h in hits]
            dcg = sum(x / math.log2(i + 2) for i, x in enumerate(rel))
            ideal = sum(1 / math.log2(i + 2) for i in range(min(5, len(labels))))
            metrics.append(
                [
                    sum(rel) / 5,
                    sum(rel) / len(labels),
                    1 / (rel.index(1) + 1) if any(rel) else 0,
                    dcg / ideal,
                ]
            )
        scores[rank] = list(map(statistics.mean, zip(*metrics)))
    return scores


def baseline(src, cmd, q):
    # Same files, fixed string, document membership. Include traversal and process startup.
    needle = q.encode()

    def direct():
        return sum(needle in f.read_bytes() for f in src.rglob("*") if f.is_file())

    def rg():
        return len(
            subprocess.check_output(
                [
                    "rg",
                    "--no-config",
                    "--hidden",
                    "--no-ignore",
                    "-l",
                    "-F",
                    "--",
                    q,
                    ".",
                ],
                cwd=src,
            ).splitlines()
        )

    def cli():
        return call(*cmd, "search", q)["total"]

    results = {}
    expected = direct()
    for fun in [direct, rg, cli]:
        if fun() != expected:
            raise ValueError("membership count mismatch")
        values = []
        for _ in range(5):
            t = time.perf_counter()
            if fun() != expected:
                raise ValueError("membership count mismatch")
            values.append((time.perf_counter() - t) * 1000)
        results[fun.__name__] = values
    return results


def measure(scale, base):
    src = data / scale
    runs = {}
    for n in [1, 2, 4]:
        db = base / str(n)
        cmd = [exe, "--index", db]
        runs[n] = timed(*cmd, "--threads", n, "index", src)
        print(scale, n, runs[n]["wall"], file=sys.stderr, flush=True)
    result = {"builds": runs, "size": space(db), "stats": call(*cmd, "verify")}
    assert result["stats"]["files"] == sum(
        r["files"]
        for r in json.loads(Path("reports/corpus.json").read_text())[
            : 4 if scale == "small" else 7
        ]
    )
    queries = {}
    for q in [
        "SearcherBuilder",
        "return",
        r"/fn\s+[a-z_]+/",
        "symbol:SearcherBuilder",
        "(RegexSet OR SearcherBuilder) AND lang:rust",
    ]:
        b = call(*cmd, "bench", q, "--runs", 200)
        b["us"] = quant(b["samples_us"])
        queries[q] = b
    result["queries"] = queries
    result["clients"] = {
        n: call(*cmd, "bench", "SearcherBuilder", "--clients", n, "--runs", 200)
        for n in [1, 2, 4]
    }
    result["baseline"] = {
        q: baseline(src, cmd, q) for q in ["SearcherBuilder", "return"]
    }
    if scale == "small":
        result["ranking"] = ranking(cmd)
    result["profile"] = call(bin_dir / "examples/profile", src, db)
    # Mutate only a disposable copy. Use the same input for incremental vs full builds.
    copy = base / "copy"
    shutil.copytree(src, copy)
    db = base / "maintenance"
    cmd = [exe, "--index", db]
    call(*cmd, "index", copy)
    sizes = [space(db)]
    updates = []
    for i in range(4):
        (copy / f"delta{i}.rs").write_text(f"fn added{i}() {{}}\n")
        updates.append(timed(*cmd, "update", copy))
        sizes.append(space(db))
    full = timed(exe, "--index", base / "full", "index", copy)
    compact = timed(*cmd, "compact")
    sizes.append(space(db))
    assert call(*cmd, "verify")["files"] == full["details"]["files"]
    result.update(sizes=sizes, updates=updates, full=full, compact=compact)
    return result


def version(*cmd):
    return subprocess.check_output(cmd, text=True).splitlines()[0]


if __name__ == "__main__":
    results = {
        "environment": [
            platform.platform(),
            version("rustc", "-V"),
            version("rg", "--version"),
            sys.version.split()[0],
        ]
    }
    for scale in ("small", "large"):
        with tempfile.TemporaryDirectory(dir=data) as temp:
            results[scale] = measure(scale, Path(temp))
            Path(sys.argv[2]).write_text(json.dumps(results, indent=2) + "\n")
