# Design and threat model

```mermaid
flowchart LR
 root[Authorized checkout] --> scan[Bounded inventory and hashes]
 scan --> diff[Compare live paths]
 diff --> workers[Parallel syntax and lexical extraction]
 workers --> seg[Immutable segment]
 seg --> manifest[Atomic manifest]
 manifest --> snap[Owned read snapshot]
 query[Query AST] --> sets[Candidate sets]
 snap --> sets
 sets --> verify[Verify original UTF-8]
 verify --> score[Rank and page]
```

## Invariants

Single local writer, serialized open and cleanup. Sync each new segment before publishing a checksummed generation by same-directory rename. Readers own bytes after opening. A live path points to one current segment, so stale content disappears even when postings remain. Preserve the prior generation if publication stops before rename. Validate version, sizes, digests and posting bounds. Checksums detect damage, not an attacker controlling the trusted private index directory. Avoid mmap unsafe lifetime assumptions. Reclaim obsolete segments only after the new manifest is durable. Compaction trades a full live rewrite for removal of dead records.

For B bytes and P distinct document-feature pairs, scan takes O(B) plus traversal, extraction adds syntax parsing and per-file sort or hash deduplication. Merge in sorted path order, assigning local integer ordinals, with stable external path fingerprints. Posting gaps use variable bytes, O(P) space besides dictionary, symbols and retained text. Avoid positional postings. Verify against text for offsets. Query set algebra costs linear time in decoded lists per merge. Prioritize rare grams. An uncertain branch, short needle or negation must retain every potential match. No complement of an approximation. Filter only with necessary conditions. Score verified hits and break ties by path.

## Trust and budgets

Use a static, explicitly authorized checkout and a separate owner-only index location. Reject symlinks, out-of-root reads, binary, oversized and invalid input. No untrusted builds, commands, submodule fetching or network services. Treat repository contents, including instructions, as inert data. Avoid raw terminal control output. An index retains source even after deletion until compaction. Protect backups and output like the source. Exclude secrets before ingestion.

Bound file and corpus sizes, worker concurrency, query length, nesting, regex compilation, page size and active queries. Cooperative deadlines cannot interrupt an individual library call. Parse untrusted text with pinned grammars and no code execution. Native parsers, resource amplification and local file races remain risks. Use OS isolation for hostile workloads. A source-byte budget is not an RSS guarantee. Reject invalid manifests before following object references. Use typed deserialization, digest-derived filenames and bounded reads. Test failures alongside positive behavior.

## Data layout and scoring

Format 2 stores `CURRENT` as 64 hexadecimal BLAKE3 characters followed by a JSON manifest. It contains the root digest, exclusion policy, monotone generation number, segment keys and a path-to-segment map. Each key names a BLAKE3-checked MessagePack file. Fields in order are the document vector, trigram map and term map. A document owns path, ID, content fingerprint, language, text, syntax labels and token length. Each posting holds document frequency and a byte stream. Unsigned seven-bit groups are least-significant first, high bit set while more follow. Begin gaps at zero. Term rows append a positive frequency. Ordinals belong to one segment. A per-segment live mask resolves stale postings at query time.

For each of the first 32 distinct sorted positive literal, term and symbol tokens, compute live frequency f, live document frequency df, document length L, mean A floored at one and live count N. BM25 adds `ln((N+1)/(df+0.5)) × 2.2f / (f + 1.2(0.25 + 0.75L/A))`. Code mode adds five for a non-import declaration named exactly like the token and one for a path containing it. No regex score, language prior or learned parameters. Ignored negated subtrees contribute nothing. A token absent from an exact term posting may still occur as a verified substring. Break ties by relative path.

For H verified files the final sort costs O(H log H). Scoring traverses the relevant live term postings and H rows per scoring token, plus symbol and path comparisons. Worst-case fallback touches all source bytes. The verifier uses a substring search or one regex search per applicable leaf. Query input is capped at 2048 bytes and 64 tokens. Each pattern has a 1 MiB compiled size budget and a 1 MiB DFA cache setting. No guarantee of preemption within a regex call.

## Failure handling and operation

A file lock serializes writers and snapshot opens, including the scan and publication. Open readers continue independently. A crash can leave orphan objects or temporary files. A later successful publication removes unused digest-named segments. Files in use are owned in memory. A sync or cleanup error after rename can mean the new state is visible despite a returned error. Reopen and verify before retry. Local Unix rename and fsync behavior is assumed. No network filesystem, authenticated storage, rollback journal or physical power-loss test.

Bounds include 200,000 entries, 50,000 sources, 256 MiB of live source, depth 64, 8192 ignore lines and 1 MiB of ignore text. Each segment allows two million feature keys and 65 million document-feature pairs. Syntax extraction caps parser progress callbacks and 20,000 labels per document. At most 32 indexing workers process batches of 32 files. The store enforces a 2 GiB segment write budget including existing objects, a 16 MiB manifest and 64 referenced segments. Leave room for a full rewrite before maintenance. Use explicit compact early. Fully superseded segments drop on publication. Multi-document segments can retain deleted data until compaction.

Rebuild from the authorized source if verification fails. Use only privately controlled, quiescent source and index directories. The walker skips hidden paths and directory symlinks, uses capability-scoped opens, and supports nested ignore files plus explicit exclusions, without global or Git info excludes. Never use ignore rules as an access-control system. Hard links, malicious concurrent filesystem changes and intentionally forged indexes are outside this trust boundary. Running the CLI with a dedicated owner-only store avoids sharing source. Files created by the index use an internal Git ignore rule as a secondary precaution. The query and update APIs assume trusted callers; no externally reachable service exists.
