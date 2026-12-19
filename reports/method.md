# Measurement protocol

Run the commands in the README on a quiet Unix host. Evidence here uses an Apple M4 Pro, 12 logical cores, 24 GiB, ARM64 release mode, native filesystem. Exact software versions accompany each JSON run. Disk cache was uncontrolled. Reading recently prepared source and indexes warms it. We did not evict other users' filesystem pages. A new CLI process is cold with respect to the application only. No device-cold claim.

* Indexing uses fresh stores for 1, 2 and 4 workers in sequence. One build per setting includes discovery, hashes, parse, merge, serialization, sync and process exit. CPU is summed child user and system seconds divided by wall seconds (one full core equals 1). Peak RSS comes from wait4, bytes on macOS and converted from KiB on Linux. File size includes manifests and marker files. Throughput uses decimal MB and physical lines, including blank and comment lines. Scan and single-thread syntax probes isolate stages. Do not add these probes to estimate parallel wall time.
* Query timing uses one warmup then 200 repetitions of each fixed query in one process, default code ranking and a 20-document page. Nearest-rank p50, p95 and p99 are microseconds measured inside the engine from parse through excerpts. Exclude CLI startup, loading, lock admission and JSON. The regex uses a two-byte fixed prefix and tests a fallback. Concurrent QPS includes worker startup, independent repeated calls on the same immutable index, and joins. Closed loop, one to four clients, no result caching. Tails are estimates within a run. Host load, cache order and frequency scaling can shift them.
* Fresh CLI estimates, Python byte containment with traversal and ripgrep fixed-string file lists share document membership and compare counts. Each gets one warmup and five samples in ms. They do different work. Siftline loads its full index, scores, builds excerpts and emits JSON, while ripgrep emits matching filenames and Python counts. Python runs in process. Resident query latency excludes both build and load, so use the fresh CLI column for one-off decisions. Compute repeated-query break-even only when per-query savings are positive.
* Posting probe starts from the same decoded gram rows. Time construction then full iteration and ordinal sum for fixed u32 vectors and checked variable-byte decode with allocation. Verify equal sums. Byte counts exclude dictionary keys, allocation overhead and spare capacity. Full posting totals include u32 term frequencies. Report whole-store ratio separately.
* Maintenance copies each scale, adds one tiny Rust file per update for four updates, then compares the fourth against a fresh full build on exactly the same tree. Times include loading, full scan and publication. Compaction reindexes live documents without disk source access. Record logical disk bytes before, after each update and after compaction.
* Relevance uses twelve fixed primary-definition judgments, binary precision, recall, reciprocal rank and nDCG at five, averaged equally by query. Treat these as navigational labels with incomplete judgments. Ranking is separate from exact document membership. The oracle compares path sets for 23 hand-coded queries per scale and also checks ripgrep for ten literal cases. No supported-case mismatch is acceptable.

## Controlled posting comparison

The release example posting_cost preselects the same gram lists for both representations and predecodes one set before timing. It copies fixed u32 IDs or decodes gap bytes, applies the same frequency stopping criterion and sorted intersections, and verifies every survivor against text. One warmup per mode precedes 200 interleaved pairs with alternating order. Compare every result vector. Timings omit planning, file loading, scoring and output.

| Large literal | Fixed median µs | Encoded median µs |
|---|---:|---:|
| SearcherBuilder | 27.83 | 31.96 |
| return | 1131.88 | 1329.79 |
| TestSuite | 107.38 | 125.17 |

[Small raw ns](postings-small.json) and [large raw ns](postings-large.json) show the latency price of compression. A fresh CLI invocation is slower than ripgrep on both large workloads. Under steady repetition of the rare literal the arithmetic crossover versus invoking ripgrep afresh is roughly 33 queries including initial build and load. This estimate divides 6.081 seconds by 0.187365 seconds saved per query. It is not a measured mixed-workload crossover.

Definition judgments were made by an independent agent on the four-repository subset. See [review](review.md) for the sparse-label interpretation and the independent validation of the experiment.
