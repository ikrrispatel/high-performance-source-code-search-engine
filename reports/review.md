# Independent engineering review

Two agents performed read-only reviews. A separate agent labeled definition targets before retrieval or scoring was built. None of this evidence is a human review.

## Engine

Review of cc27e2a covered sorted IDs, Boolean operators, regex inference, live-mask scoring, Tree-sitter metadata, disk safety, concurrency and API boundaries. The reviewer found three high-priority issues. Each was addressed before the performance comparison.

| Risk | Remediation | Evidence |
|---|---|---|
| Plain update could reintroduce a previously excluded file | Persist policy in format 2 and inherit through compaction. Require a rebuild to change it. | 182b3df, tests/safety.rs |
| Reverting file contents could accumulate duplicate segment references and exhaust the read budget | Discard unreferenced segments and remap all survivors before appending. An identical segment can only contain paths wholly replaced by this delta. | 182b3df, repeated A/B reverts, load and verify |
| Source-bearing indexes could enter Git | Ignore default index path and write a wildcard Git ignore file in new dedicated stores | 182b3df, Git ignore check and store test |

Also reject overlong and malformed token filters, accept qualified import names, enforce the dictionary budget after insertion, cap ignore files and parser work, and validate symbol ranges at read and retrieval time. Incompatible versions, invalid ranges with a valid digest, and ignore overflows have regression tests. Follow-up at db5f8fa rechecked the high findings, design and CI configuration, and identified no outstanding material blocker in that review. The standalone reproduction block now includes the CLI path. Hosted CI remains a separate check.

## Experiments

The second reviewer independently reconciled 38,754 matched query/document pairs across 46 query/scale comparisons including 20 ripgrep checks. The reviewer found a real failure mode in optimized Python. Under -O, validation expressions could disappear along with timed function calls. Measurements here ran with assertions enabled. The scripts now reject this mode and time explicit calls. A separate probe compares fixed versus encoded lookup with identical verification.

Only six of the twelve small-corpus judgments concern languages with AST extraction. The others cover C++ and TypeScript lexical search. There are 16 labeled relevant paths total, so even perfect ordering would give precision@5 of 16/60. Preserve the negative result against raw frequency. No general relevance claim is supported. The fixed-vector probe favors resident speed. The codec was retained for compact payloads. Full CLI loading remains expensive.

## Remaining boundaries

Single writer and serialized opens, trusted index ownership, best-effort extraction, full rescan during update, full rewrite during compaction, bounded cooperative cancellation and warm filesystem uncertainty are documented. No arbitrary source execution, unsafe Rust in the engine, external service or third-party source bundle is required. Dependency and history scans are separate from review. No known unresolved high or critical technical findings in this scope.

## Supplemental security review

The registry Rust rules flagged three experiment uses of std::env::args. No example used argv[0] as an authority, but missing arguments could panic. Required typed Clap paths now produce usage errors in all three examples. All three reject missing arguments with exit 2. Rebuilt release examples reproduced both oracle files byte for byte, both parse totals and the same fixed versus encoded matching counts. The rerun of 11 p/rust rules found no issues across 15 scanned files.
