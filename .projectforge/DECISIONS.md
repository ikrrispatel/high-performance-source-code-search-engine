# Decisions

Use a project-scoped native ARM64 toolchain. Preserve the configured linked Git author on the bootstrap commit too. The workspace initializer hardcodes a different identity, so this repository uses the template instructions with a manual bootstrap. Keep untrusted source and build caches outside Git. No code reuse from reference repositories.

Differential testing shrank an apparent mismatch to an ordering error in the test harness. Numeric vector indices had been compared to lexicographically sorted document ordinals. Zero-pad synthetic paths and retain the failing seed.
