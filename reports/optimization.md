# Performance evidence

[Method](method.md) · [Before](baseline.json) · [After](results.json) · [Provenance](corpus.json)

The large baseline decoded all grams even when few files survived, and scanned 11,364 files for a single symbol. Checked gram decode and sum was much more expensive than iterating fixed vectors. We stopped adding gram constraints when the next posting list exceeded 16 times the surviving set, and required the spelling of syntax names in the source. Each omitted intersection can only add candidates. Exact verification still decides membership.

The selective literal now verifies 15 files instead of 13. The symbol query checks 15 instead of 11,364. An intermediate large-scale 100-sample probe measured literal and symbol medians of 319 and 503 µs before, then 127 and 8 µs after. Common return went from 8,306 to 8,520 µs. Below are the full 200-sample runs, including any regressions. The later build also adds range and parser checks. These runs are descriptive, with no statistical significance claim.

| Scale | Workers | Seconds | Files/s | Lines/s | MB/s | Cores | Peak MiB | Speedup | Efficiency |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| small | 1 | 0.785 | 1,202 | 604,846 | 19.76 | 0.97 | 122.0 | 1.00× | 100.0% |
| small | 2 | 0.560 | 1,685 | 848,075 | 27.70 | 1.56 | 131.2 | 1.40× | 70.1% |
| small | 4 | 0.378 | 2,497 | 1,256,599 | 41.04 | 2.26 | 129.2 | 2.08× | 51.9% |
| large | 1 | 12.399 | 917 | 332,120 | 10.75 | 0.99 | 891.3 | 1.00× | 100.0% |
| large | 2 | 8.521 | 1,334 | 483,232 | 15.64 | 1.65 | 881.5 | 1.45× | 72.7% |
| large | 4 | 5.828 | 1,950 | 706,535 | 22.86 | 2.52 | 903.3 | 2.13× | 53.2% |

## Small corpus

| Query | Prior p50 µs | p50 µs | p95 µs | p99 µs | Candidates | Hits |
|---|---:|---:|---:|---:|---:|---:|
| SearcherBuilder | 72 | 50 | 70 | 95 | 12 | 9 |
| return | 689 | 723 | 780 | 825 | 691 | 687 |
| /fn\s+[a-z_]+/ | 301 | 311 | 323 | 332 | 944 | 282 |
| symbol:SearcherBuilder | 22 | 6 | 12 | 20 | 12 | 1 |
| (RegexSet OR SearcherBuilder) AND lang:rust | 117 | 104 | 174 | 248 | 28 | 25 |

Resident SearcherBuilder throughput and p50 / p95 response time in µs

* 1 client — 18,345 queries/s, 53 / 58 µs

* 2 clients — 31,617 queries/s, 58 / 79 µs

* 4 clients — 56,796 queries/s, 63 / 81 µs

Fresh command median ms by document membership task

* SearcherBuilder — Python 25.56, ripgrep 16.79, Siftline 35.70

* return — Python 23.81, ripgrep 27.25, Siftline 36.29

Load took 29.45 ms. Store size 20,302,799 bytes (1.31× source). Posting payload 2,519,187 versus 9,441,068 fixed bytes (73.3% smaller). Gram-only construction took 4,651 vs 2,330 µs and decode plus sum 14,558 vs 845 µs. Compression saves payload but costs CPU.

Scan including reads and hashes took 0.033 s (476.1 MB/s). Serial syntax extraction parsed 7,586,447 bytes in 0.432 s (17.6 MB/s), yielding 9,416 labels.

Four update times in seconds were 0.087, 0.085, 0.086, 0.085. Final update vs comparable full build 0.085 vs 0.367 s (4.33×). Compaction took 0.362 s. Bytes before, after each addition and after compaction were 20302799, 20303224, 20303649, 20304074, 20304499, 20304038.


## Large corpus

| Query | Prior p50 µs | p50 µs | p95 µs | p99 µs | Candidates | Hits |
|---|---:|---:|---:|---:|---:|---:|
| SearcherBuilder | 305 | 165 | 177 | 194 | 15 | 9 |
| return | 8278 | 8888 | 9660 | 10283 | 7970 | 7961 |
| /fn\s+[a-z_]+/ | 3880 | 3868 | 4182 | 4333 | 11364 | 622 |
| symbol:SearcherBuilder | 510 | 8 | 11 | 14 | 15 | 1 |
| (RegexSet OR SearcherBuilder) AND lang:rust | 497 | 376 | 449 | 503 | 36 | 25 |

Resident SearcherBuilder throughput and p50 / p95 response time in µs

* 1 client — 7,348 queries/s, 130 / 149 µs

* 2 clients — 11,899 queries/s, 157 / 189 µs

* 4 clients — 24,265 queries/s, 153 / 202 µs

Fresh command median ms by document membership task

* SearcherBuilder — Python 315.28, ripgrep 187.53, Siftline 282.23

* return — Python 294.21, ripgrep 290.66, Siftline 294.30

Load took 252.66 ms. Store size 185,581,931 bytes (1.39× source). Posting payload 26,396,137 versus 96,659,508 fixed bytes (72.7% smaller). Gram-only construction took 33,506 vs 23,558 µs and decode plus sum 136,049 vs 8,144 µs. Compression saves payload but costs CPU.

Scan including reads and hashes took 0.361 s (369.0 MB/s). Serial syntax extraction parsed 125,325,727 bytes in 9.641 s (13.0 MB/s), yielding 276,727 labels.

Four update times in seconds were 0.689, 0.677, 0.680, 0.688. Final update vs comparable full build 0.688 vs 5.965 s (8.67×). Compaction took 5.920 s. Bytes before, after each addition and after compaction were 185581931, 185582356, 185582781, 185583206, 185583631, 185583136.

## Primary definition relevance

| Method | Precision@5 | Recall@5 | MRR@5 | nDCG@5 |
|---|---:|---:|---:|---:|
| path | 0.1500 | 0.5417 | 0.2597 | 0.3209 |
| frequency | 0.2333 | 0.8750 | 0.7778 | 0.8026 |
| bm25 | 0.2167 | 0.8333 | 0.5306 | 0.6070 |
| code | 0.2333 | 0.8750 | 0.6903 | 0.7408 |

Code boosts improved over plain BM25. Raw term frequency had the best MRR and nDCG on these 12 labels. No parameters were fit to this set.
