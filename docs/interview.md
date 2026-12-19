# Interview guide

**Why does a trigram filter work?** A byte substring of length m contains m−2 overlapping triples. Every real containing document contributes all of them. Their locations can be unrelated, so the intersection is only a superset. Show this with `abcxxxbcdy` and `abcd`. An exact substring check removes the false positive. For UTF-8 this works even when windows cut a code point, provided both ends use identical bytes.

**Which operations are safe?** Intersection and union are monotone over supersets. Complement reverses containment. Returning all documents for NOT and evaluating the negated predicate exactly is sound. Regex HIR required concatenands, captures and positive minima can supply mandatory literals. Alternations and optional branches can invalidate this proof. A finite automaton then checks the actual pattern. Cost depends on compiled expression size as well as input length.

**Why two indexes?** Trigrams find arbitrary fragments. The inverted word dictionary provides exact identifier membership, document frequency and per-file term frequency. Hash tables accumulate sparse features in expected constant time per insertion. Sorted dictionaries trade logarithmic lookup for deterministic ordered serialization. A two-pointer merge walks each ordered input at most once. Variable-byte gaps fit values below 128 in one byte. Smaller streams can improve locality, yet decoding and allocation can dominate warm intersections.

**How is relevance evaluated?** Document frequency penalizes common terms. Saturating term frequency limits repetition and length normalization discounts large files. MRR rewards an early first relevant answer. nDCG also rewards later relevant answers with diminishing weight. Show why high exact recall does not guarantee a good first answer. A token-frequency baseline beat both weighted methods on this small evaluation.

**What does parsing add?** A concrete syntax tree supplies named children and ranges. Distinguish a method declaration from a call with grammar-specific node kinds. It cannot establish which overload a call resolves to. Error recovery helps partial files but does not guarantee complete metadata. Parse only changed documents during refresh.

**How does Rust help?** Workers borrow source slices for local token counts. Long-lived documents own source strings and postings. An Arc lets multiple callers hold a generation without copying it. A short RwLock protects the current Arc. Admission uses an atomic permit released by Drop, including error paths. Pool size and batch size constrain parallel working data. The serial scan, merge and sync bound scaling even with more cores.

**Why avoid memory mapping?** Mapping can avoid opening-time decoding with an offset-addressable format. File truncation or mutation during access complicates safety. Here private owned buffers simplify reclamation and crash boundaries but impose a measurable startup cost. Compare a 253 ms load against a sub-millisecond selective lookup before choosing a CLI or persistent caller.

**How would you extend it?** Benchmark a block directory with skip points against broad posting lists. Measure reduced decode work against metadata bytes and additional branches. Require the same oracle results and account for first-query latency and construction cost before adopting it.
