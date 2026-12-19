# Siftline v0.1.0 · publication review

## Owner approval

On December 19, 2026 the project owner confirmed human review of commit `0fd8cd724da2fb092e381f7467b03cbbed0c64f1`, the consolidated delivery report, measured benchmarks, documented limitations and independent engineering review. The owner explicitly approved public release under `ikrrispatel/high-performance-source-code-search-engine`. This satisfies the separate human review requirement for portfolio rank 14.

The release preserves the implementation and measurements. It includes the original MIT-licensed source, tests, experiments, CI and derived evidence. Prepared third-party source, archives, local indexes and credentials remain outside the release.

## Reconciliation

All 26 commits through the reviewed revision matched the configured Git identity and the authenticated GitHub account's linked email. The 24 distinct milestone commits have 144 ordered lifecycle events. Validation checked each changed path, parent revision and committed and verified HEAD. Release administration is outside those counts.

## Validation record

- `make test` runs Rust formatting, Clippy across all targets with warnings as errors, locked tests and a local definition/update smoke search. 19 tests passed, including a 128-case differential property with five predicates per generated collection and a separate postings property. `cargo llvm-cov --locked --offline --summary-only` measured 1,296 of 1,380 lines (93.91%), 85.01% regions, 95.92% functions. Branch coverage was unavailable in this run. No Miri or sanitizer result is claimed for the native grammars.
- [Review](review.md) and [design](../docs/design.md) record review findings, controls and limits. Tested crash boundaries use fault fixtures and failed updates rather than power interruption. The 14 expected syntax labels in four language fixtures all matched kind and name with ranges containing the name. This is fixture evidence only.
- [Corpus](corpus.json), [measurement protocol](method.md), [performance](optimization.md), [small](oracle-small.json) and [large](oracle-large.json) oracle outputs record the two data scales. These results include slower one-off searches, compression CPU costs, limited ranking evidence and the common-term regression.
- Gitleaks 8.30.1 history and working tree scans with redaction found no leaks. Trivy 0.77.0 filesystem checks reported zero Cargo.lock vulnerabilities and no blocking findings. Cargo audit 0.23.0 checked 117 packages against 1,663 advisories with no vulnerabilities. Semgrep 1.189.0 ran three local rules and eleven additional Rust registry rules. The three example argument warnings were remediated and the rerun was clean. Findings apply only to the scanned inputs and databases.
- [License review](../references/LICENSE_REVIEW.md) and [dependency inventory](../references/dependencies.json) cover original MIT work, supporting crates and local-only upstream sources. The source repository excludes archives, prepared data, index generations, build outputs and the local graph.
- CI configuration uses read-only permissions, a pinned checkout, locked Rust builds, digest-verified scanner binaries and a self-contained search fixture. YAML and local checks passed. See the [hosted workflow history](https://github.com/ikrrispatel/high-performance-source-code-search-engine/actions/workflows/ci.yml) for branch and tag results.
- Reproducible commands and measurement limits are in [README](../README.md). [Resume evidence](resume-evidence.md) links supported claims. The workspace gate and reconciliation record are in [.projectforge](../.projectforge/STATUS.md).

The [versioned release](https://github.com/ikrrispatel/high-performance-source-code-search-engine/releases/tag/v0.1.0) identifies the published revision. Interpret the results with the [method and cache limitations](method.md) and [full comparison tables](optimization.md).
