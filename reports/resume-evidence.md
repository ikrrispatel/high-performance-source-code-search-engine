# Siftline · High-performance source code search engine

Rust, Rayon, Tree-sitter, regex, MessagePack, BLAKE3, Python measurement tools and GitHub Actions. Suitable for software, search, backend, systems, developer infrastructure, performance, quantitative development, information retrieval and research engineering internships, co-ops and fellowships.

## Selectable bullets

- Indexed 4.12 million physical lines across 11,364 files in seven public repositories in 5.83 seconds by building a bounded Rust and Rayon pipeline for byte trigrams, term frequencies and Tree-sitter definitions.
- Reduced posting payload by 72.7% against fixed-width IDs and counts by implementing gap encoding and checked variable-byte decoding, storing 26.4 MB versus 96.7 MB.
- Cut resident median definition lookup from 510 to 8 µs on a fixed large-corpus query by using required name trigrams before exact syntax verification.
- Updated a 133 MB source corpus in 0.688 seconds versus a 5.965-second matched rebuild by indexing a one-file addition in an immutable delta segment.
- Matched exhaustive path sets on all 46 query/scale cases by combining conservative Boolean and regex planning with exact verification, including 20 ripgrep cross-checks.

## Evidence boundaries

See [results](optimization.md), [samples](results.json), [corpus](corpus.json), [method](method.md) and [oracle](oracle-large.json). Four-worker throughput on this ARM64 host was 1,950 files/s, 706,535 physical lines/s and 22.86 MB/s. Peak RSS was 903.3 MiB. The full store was 185.6 MB including original text and labels. Posting savings do not describe total disk or memory savings. The rare literal `SearcherBuilder` took 165/177/194 µs at p50/p95/p99 with a resident snapshot. On that literal, a fresh Siftline CLI process took 282.23 ms median compared with 187.53 ms for ripgrep. Siftline loads, ranks and returns excerpts while ripgrep lists files. Physical disk-cache state was uncontrolled. For the common literal `return`, resident median latency regressed from 8,278 to 8,888 µs. The definition result covers one warm query over 200 repetitions. Updates were tiny file additions with a full fingerprint scan. No cloud scale, user impact, adoption, production traffic or generalized ranking uplift was measured.

On 12 agent-labeled definition queries, code ranking reached MRR@5 of 0.690 compared with 0.531 for BM25 and 0.778 for raw frequency. Only six queries used a language with syntax extraction. See [judgment and evaluation limits](review.md).

[Project](https://github.com/ikrrispatel/high-performance-source-code-search-engine) · [Versioned evidence](https://github.com/ikrrispatel/high-performance-source-code-search-engine/tree/v0.1.0/reports)

**ATS keywords** Rust, systems programming, information retrieval, inverted index, trigrams, posting lists, compression, Boolean search, regular expressions, BM25, static analysis, syntax trees, concurrent programming, incremental indexing, crash consistency, property testing, benchmarking, CI.
