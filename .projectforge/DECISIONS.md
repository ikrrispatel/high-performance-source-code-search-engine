# Decisions

Use a project-scoped native ARM64 toolchain. Preserve the configured linked Git author on the bootstrap commit too. The workspace initializer hardcodes a different identity, so this repository uses the template instructions with a manual bootstrap. Keep untrusted source and build caches outside Git. No code reuse from reference repositories.

Differential testing shrank an apparent mismatch to an ordering error in the test harness. Numeric vector indices had been compared to lexicographically sorted document ordinals. Zero-pad synthetic paths and retain the failing seed.

## Implementation choices and measured consequences

Use owned MessagePack snapshots over file-backed mmap for predictable ownership. The resulting per-command open cost is substantial. Favor the resident library for repeated work. Keep custom checked delta streams for payload savings despite slower decode. Skip a broad posting only when remaining files can be verified directly. Retain exact scans for uncertain regexes and Unicode folding. Do not add implicit network access, file watching or a browser surface. These choices and the benchmarks are described in docs/design.md and reports/optimization.md.

The durable vault selects a required human results review before publication. The release permission is automatic once the required review and gates pass. The independent reviews are technical evidence and cannot certify that a human read the results.
