"""Prepare fresh local-only source subsets. Never execute or unpack archive paths blindly."""

import collections
import hashlib
import json
import pathlib
import subprocess
import sys
import tarfile

PINS = [
    (
        "BurntSushi/ripgrep",
        "3e85c6c148fdce38a99ceeb9d2780dc7b03b4a4f",
        "MIT OR Unlicense",
        "",
        "rs",
    ),
    (
        "rust-lang/regex",
        "fde4946d4a3cb367338a21493ec91ec7106a12b4",
        "MIT OR Apache-2.0",
        "",
        "rs",
    ),
    (
        "google/googletest",
        "784e0bed096412f1ce2e623283478ad0019411a8",
        "BSD-3-Clause",
        "",
        "cc h",
    ),
    (
        "vuejs/core",
        "c4718f17f1b168317f326c916419ca26696ffced",
        "MIT",
        "packages/",
        "ts",
    ),
    (
        "junit-team/junit-framework",
        "f94bf3e85855fba99f0651abe09d2e39285cbaac",
        "EPL-2.0",
        "",
        "java",
    ),
    (
        "python/cpython",
        "d12b43d64556ac38dedfbebea2de99d73e624294",
        "PSF-2.0 and included notices",
        "Lib/",
        "py",
    ),
    (
        "golang/go",
        "203c30e5a71d9c7be4c271af79364a1120c6c541",
        "BSD-3-Clause",
        "src/",
        "go",
    ),
]


def collect(base, pin):
    repo, sha, license_name, prefix, extensions = pin
    name = repo.split("/")[1]
    archive = base / (sha + ".tar.gz")
    if not archive.exists():
        tmp = archive.with_suffix(".part")
        subprocess.run(
            [
                "curl",
                "-fsSL",
                "--proto",
                "=https",
                "--retry",
                "3",
                f"https://codeload.github.com/{repo}/tar.gz/{sha}",
                "-o",
                tmp,
            ],
            check=True,
        )
        tmp.rename(archive)
    digest = hashlib.sha256()
    counts = collections.Counter()
    for scale in ["small", "large"] if pin in PINS[:4] else ["large"]:
        (base / scale / name).mkdir(parents=True, exist_ok=True)
    with tarfile.open(archive, "r|gz") as tar:
        for entry in tar:
            if entry.isdir():
                continue
            rel = entry.name.partition("/")[2]
            parts = rel.split("/")
            if (
                not entry.isfile()
                or not rel.startswith(prefix)
                or any(
                    p.startswith(".") or p in ("", "vendor", "testdata", "node_modules")
                    for p in parts
                )
                or pathlib.Path(rel).suffix[1:] not in extensions.split()
            ):
                counts["outside_selection"] += 1
                continue
            if entry.size > 524288:
                counts["oversize"] += 1
                continue
            data = tar.extractfile(entry).read()
            try:
                data.decode()
                if b"\x00" in data:
                    counts["binary"] += 1
                    continue
            except UnicodeDecodeError:
                counts["invalid"] += 1
                continue
            for scale in ["small", "large"] if pin in PINS[:4] else ["large"]:
                target = base / scale / name / rel
                target.parent.mkdir(parents=True, exist_ok=True)
                with target.open("xb") as out:
                    out.write(data)
            counts["files"] += 1
            counts["lines"] += data.count(b"\n") + int(
                bool(data) and not data.endswith(b"\n")
            )
            counts["bytes"] += len(data)
            digest.update(rel.encode() + b"\0" + hashlib.sha256(data).digest())
    if not counts["files"]:
        raise ValueError(repo)
    return dict(
        url="https://github.com/" + repo,
        commit=sha,
        license=license_name,
        language=extensions,
        sha256=digest.hexdigest(),
        **counts,
    )


if __name__ == "__main__":
    from concurrent.futures import ThreadPoolExecutor

    root = pathlib.Path(sys.argv[1])
    root.mkdir()
    with ThreadPoolExecutor(4) as executor:
        print(
            json.dumps(
                list(executor.map(lambda pin: collect(root, pin), PINS)), indent=2
            )
        )
