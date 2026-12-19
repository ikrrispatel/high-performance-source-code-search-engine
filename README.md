# Siftline

A local source search engine in Rust. It builds immutable trigram and term indexes, verifies matches against the original UTF-8 bytes, then ranks files with lexical and syntax evidence. Use the Rust library for repeated queries and the JSON CLI to build, inspect and maintain a snapshot.

**Where the index paid off.** On seven pinned public repositories, `SearcherBuilder` survived in just 15 of 11,364 files. Nine contained the literal. One defined the symbol. Resident median latency was 165 µs for the literal and 8 µs for the definition. A fresh CLI query took 282 ms including startup and index loading. Ripgrep took 188 ms on the same literal file-list task. For an occasional search, the index costs more than it saves.

## Search this project

Use a Unix host with Rust 1.100.1, Cargo and a C compiler for the grammars. No API keys, database or daemon. Run from the repository root. Give each index its own private directory outside the source tree.

```sh
cargo build --locked --release
export PATH="${CARGO_TARGET_DIR:-target}/release:$PATH"
work=$(mktemp -d)
siftline --index "$work/db" index src --threads 4
siftline --index "$work/db" search 'symbol:Engine AND lang:rust'
siftline --index "$work/db" search '"fn reload" AND NOT lang:python'
siftline --index "$work/db" symbol Engine
siftline --index "$work/db" update src
siftline --index "$work/db" stats
siftline --index "$work/db" verify
siftline --index "$work/db" compact
siftline --index "$work/db" bench 'Engine' --runs 200 --clients 4
```

An actual definition lookup on this repository at `fdea266` returned this subset of the JSON response.

```json
{"candidates":2,"total":1,"hits":[{"path":"service.rs","line":14,"excerpt":"pub struct Engine {"}]}
```

Responses contain one hit per file, the first witness in expression order, one-based line, absolute half-open byte range and a bounded line excerpt with its own byte offset. Symbol ranges span the declaration. Filters and pure negatives can have a zero-length witness. Treat returned paths and text as untrusted. Query and runtime errors exit 1 with JSON on stderr. Command-line usage errors use Clap diagnostics.

## Query language

```text
expr    = and ("OR" and)*
and     = unary ("AND" unary)*
unary   = "NOT" unary | "(" expr ")" | atom
atom    = word | JSON-string | /regex/ | filter
filter  = (term | lang | path | repo | symbol) ":" value
```

Operators are uppercase and explicit. Quoted phrases match exact substrings, including punctuation. Quote reserved words, paths starting with a slash, and strings containing colons. Regex uses Rust syntax, including inline flags, without backreferences or lookaround. Escape a delimiter inside a regex. Expressions operate on entire documents. `AND` can match separate lines.

| Query | Meaning |
|---|---|
| `"pub struct" AND path:src/` | Exact phrase and case-sensitive path substring |
| `term:run OR symbol:Runner` | Exact token or exact syntax label, including extracted imports |
| `repo:regex AND lang:rust` | The first path component equals regex, and the extension is rs |
| `/foo.*bar/ AND NOT path:test` | Regex with a prohibited path substring |
| `"東京"` | Case-sensitive UTF-8 substring without normalization |

For repository filters, index a parent of named checkouts. A top-level file's first component is its filename. Filter values are unquoted single words. Tokens are runs of Unicode alphanumerics and underscores up to 128 UTF-8 bytes. `search -i` applies Unicode regex case folding to literals and patterns. Filters and scoring terms stay case-sensitive. Use `--rank path|frequency|bm25|code`, `--limit` (1–1000), `--offset` and `--timeout-ms`. Pages are stable within a generation.

## How it works

1. A capability-rooted walker rejects symlinks, hidden entries, ignored paths, files over 512 KiB, NUL-containing data and non-UTF-8 input. It reads nested `.gitignore` rules. Pass repeated `--exclude` globs to `index`. Updates inherit them. Rebuild explicitly to change that policy. An inaccessible path fails the update instead of silently publishing an incomplete generation.
2. Rayon extracts syntax, overlapping three-byte windows and term counts in batches. The merge assigns deterministic segment-local ordinals and encodes sorted gaps and term frequencies. Stable external IDs hash the relative path. A rename is deletion plus insertion.
3. An expression tree combines safe posting supersets. The planner starts with low document frequencies. Short needles, case folding, negation and uncertain regex branches can require every file. Every result is verified. See the [design and threat model](docs/design.md) and [reference matrix](references/REFERENCE_ANALYSIS.md).
4. Tree-sitter recognizes selected declarations and imports in Rust, Python, Go and Java. C++ and TypeScript are searched lexically. Import lists, decorators, method context, incomplete syntax and preceding comments are best effort. There is no type resolution, graph traversal or cross-language linking.
5. `update` scans and fingerprints the entire current checkout, including changes after a Git checkout. Unchanged files retain their segment. Commits with identical eligible files need no lexical change. `compact` rewrites only live documents. Keep the index private, since it contains retained source. After an interrupted update, run `verify`, then repeat the update. Rebuild a damaged index in a fresh directory.

### Library use

```rust
use siftline::{rank::Options, service::Engine};
use std::{path::Path, sync::atomic::AtomicBool, time::Duration};

fn lookup(dir: &Path) -> anyhow::Result<usize> {
    let engine = Engine::open(dir, 4)?;
    let cancel = AtomicBool::new(false);
    Ok(engine.search("symbol:Engine", &Options::default(),
                     Duration::from_secs(2), &cancel)?.total)
}
```

Share one `Arc<Engine>` across callers. Excess requests return busy. Set the supplied flag from another thread to cancel. Call `reload` after an update to install a newer snapshot. Running queries finish on their original generation. No network endpoint or source-serving web UI is enabled.

## Evidence

| Source subset | Files | Physical lines | Four-worker build | Peak RSS | Store |
|---|---:|---:|---:|---:|---:|
| Four repositories | 944 | 475,089 | 0.378 s | 129 MiB | 20.3 MB |
| Seven repositories | 11,364 | 4,117,855 | 5.828 s | 903 MiB | 185.6 MB |

* [Raw samples and comparison tables](reports/optimization.md) include CPU, scaling, throughput, memory, posting costs, p50/p95/p99, process startup, incremental updates and compaction. [Protocol](reports/method.md) describes cache and timing boundaries.
* [Small](reports/oracle-small.json) and [large](reports/oracle-large.json) exhaustive checks found zero false positives or negatives over 46 query/scale pairs. Twenty literal checks also matched ripgrep. This covers these cases only.
* Definition and path boosts improved MRR@5 from 0.531 for BM25 to 0.690. Frequency alone reached 0.778 on 12 independently labeled navigation queries. These are agent judgments on the smaller corpus.
* [Interview notes](docs/interview.md) explain the algorithms and trade-offs. [License and attribution](references/LICENSE_REVIEW.md) cover dependencies and source selection.

## Reproduce

Install Python 3.11+, make, curl, ripgrep, rustfmt and Clippy. Set `DATA` to a fresh external path. Keep several GiB free. No upstream program is executed. Use an isolated test host and leave Python assertions enabled.

```sh
make test
cargo build --release --locked --examples
cargo build --release --locked
export PATH="${CARGO_TARGET_DIR:-target}/release:$PATH"
DATA=$(mktemp -d)/public-code
python3 experiments/corpus.py "$DATA" > "$DATA.json"
diff -u reports/corpus.json "$DATA.json"
python3 experiments/check_corpus.py "$DATA"
for s in small large; do
  siftline --index "$DATA/db-$s" index "$DATA/$s"
  cargo run --release --locked --example oracle -- "$DATA/$s" "$DATA/db-$s" > "$DATA/$s.json"
  cargo run --release --locked --example posting_cost -- "$DATA/db-$s" > "$DATA/postings-$s.json"
  diff -u "reports/oracle-$s.json" "$DATA/$s.json"
done
python3 experiments/measure.py "$DATA" "$DATA/repeat.json"
```

Generate the comparison tables from the checked-in measurements with `python3 experiments/summarize.py`. Baseline revision `112fe52` and optimized revision `4739ca2` contain the two measured pipelines. Results depend on the host. Testing and experiments use only derived counts, timings and labels in Git.

MIT for original work. See [LICENSE](LICENSE).
