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
