"""Regenerate the comparison tables from raw benchmark samples."""

import json
from pathlib import Path
from statistics import median

if not __debug__:
    raise SystemExit("Run with Python assertions enabled")


def read(name):
    return json.loads(Path("reports", name + ".json").read_text())


before, after = read("baseline"), read("results")
print("""# Performance evidence

[Method](method.md) · [Before](baseline.json) · [After](results.json) · [Provenance](corpus.json)

The large baseline decoded all grams even when few files survived, and scanned 11,364 files for a single symbol. Checked gram decode and sum was much more expensive than iterating fixed vectors. We stopped adding gram constraints when the next posting list exceeded 16 times the surviving set, and required the spelling of syntax names in the source. Each omitted intersection can only add candidates. Exact verification still decides membership.

The selective literal now verifies 15 files instead of 13. The symbol query checks 15 instead of 11,364. An intermediate large-scale 100-sample probe measured literal and symbol medians of 319 and 503 µs before, then 127 and 8 µs after. Common return went from 8,306 to 8,520 µs. Below are the full 200-sample runs, including any regressions. The later build also adds range and parser checks. These runs are descriptive, with no statistical significance claim.

| Scale | Workers | Seconds | Files/s | Lines/s | MB/s | Cores | Peak MiB | Speedup | Efficiency |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|""")
for scale in ("small", "large"):
    r = after[scale]
    lines = sum(s["lines"] for s in read("corpus")[: 4 if scale == "small" else 7])
    for n, b in r["builds"].items():
        wall = b["wall"]
        ratio = r["builds"]["1"]["wall"] / wall
        print(
            f"| {scale} | {n} | {wall:.3f} | {r['stats']['files'] / wall:,.0f} | {lines / wall:,.0f} | {r['stats']['source_bytes'] / 1e6 / wall:.2f} | {b['cpu']:.2f} | {b['peak_bytes'] / 2**20:.1f} | {ratio:.2f}× | {ratio / int(n):.1%} |"
        )
for scale in ("small", "large"):
    r = after[scale]
    s = r["stats"]
    p = r["profile"]
    print(f"""
## {scale.capitalize()} corpus

| Query | Prior p50 µs | p50 µs | p95 µs | p99 µs | Candidates | Hits |
|---|---:|---:|---:|---:|---:|---:|""")
    for q, obs in r["queries"].items():
        u, v, w = obs["us"]
        text = q.replace("|", "&#124;")
        assert obs["total"] == before[scale]["queries"][q]["total"]
        print(
            f"| {text} | {before[scale]['queries'][q]['us'][0]} | {u} | {v} | {w} | {obs['candidates']} | {obs['total']} |"
        )
    print("\nResident SearcherBuilder throughput and p50 / p95 response time in µs")
    for n, b in r["clients"].items():
        samples = b["samples_us"]
        print(
            f"\n* {n} client{'s' if n != '1' else ''} — {b['qps']:,.0f} queries/s, {median(samples):g} / {samples[int(0.95 * len(samples)) - 1]} µs"
        )
    print("\nFresh command median ms by document membership task")
    for q, variants in r["baseline"].items():
        print(
            f"\n* {q} — Python {median(variants['direct']):.2f}, ripgrep {median(variants['rg']):.2f}, Siftline {median(variants['cli']):.2f}"
        )
    update = r["updates"][-1]["wall"]
    print(f"""
Load took {s["load_us"] / 1000:.2f} ms. Store size {r["size"]:,} bytes ({r["size"] / s["source_bytes"]:.2f}× source). Posting payload {s["encoded_posting_bytes"]:,} versus {s["raw_posting_bytes"]:,} fixed bytes ({1 - s["encoded_posting_bytes"] / s["raw_posting_bytes"]:.1%} smaller). Gram-only construction took {p["encoded_build_us"]:,} vs {p["raw_build_us"]:,} µs and decode plus sum {p["decode_sum_us"]:,} vs {p["raw_sum_us"]:,} µs. Compression saves payload but costs CPU.

Scan including reads and hashes took {p["scan_s"]:.3f} s ({s["source_bytes"] / 1e6 / p["scan_s"]:.1f} MB/s). Serial syntax extraction parsed {p["parsed_bytes"]:,} bytes in {p["parse_s"]:.3f} s ({p["parsed_bytes"] / 1e6 / p["parse_s"]:.1f} MB/s), yielding {p["symbols"]:,} labels.

Four update times in seconds were {", ".join(format(b["wall"], ".3f") for b in r["updates"])}. Final update vs comparable full build {update:.3f} vs {r["full"]["wall"]:.3f} s ({r["full"]["wall"] / update:.2f}×). Compaction took {r["compact"]["wall"]:.3f} s. Bytes before, after each addition and after compaction were {", ".join(map(str, r["sizes"]))}.
""")
print("""## Primary definition relevance

| Method | Precision@5 | Recall@5 | MRR@5 | nDCG@5 |
|---|---:|---:|---:|---:|""")
for method, metrics in after["small"]["ranking"].items():
    assert before["small"]["ranking"][method] == metrics
    print("| " + method + " | " + " | ".join(f"{m:.4f}" for m in metrics) + " |")
print(
    "\nCode boosts improved over plain BM25. Raw term frequency had the best MRR and nDCG on these 12 labels. No parameters were fit to this set."
)
