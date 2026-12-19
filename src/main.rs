#![forbid(unsafe_code)]
use anyhow::{Result, ensure};
use clap::{Parser, Subcommand, ValueEnum};
use serde_json::{Value, json};
use siftline::{
    rank::{Options, Ranking},
    service::Engine,
    store::Snapshot,
    update::{compact, refresh},
};
use std::{
    path::PathBuf,
    sync::atomic::AtomicBool,
    time::{Duration, Instant},
};
#[derive(Parser)]
#[command(version, about)]
struct Cli {
    /// Dedicated index directory outside the repository
    #[arg(long, global = true, default_value = ".siftline")]
    index: PathBuf,
    #[arg(long, global = true, default_value_t = 4)]
    threads: usize,
    #[command(subcommand)]
    command: Action,
}
#[derive(Subcommand)]
enum Action {
    /// Build from scratch or replace a same-root generation
    Index {
        root: PathBuf,
        #[arg(long)]
        exclude: Vec<String>,
    },
    /// Reconcile all paths while indexing only changed bytes
    Update {
        root: PathBuf,
        #[arg(long)]
        exclude: Vec<String>,
    },
    /// Rewrite only live documents and remove stale segment files
    Compact,
    /// Show storage and live inventory
    Stats,
    /// Check segment digests, ranges, fingerprints and posting invariants
    Verify,
    /// Quote the query shell argument, e.g. 'lang:rust AND /fn .+/'
    Search {
        query: String,
        #[arg(short, long)]
        ignore_case: bool,
        #[arg(long, default_value_t = 20)]
        limit: usize,
        #[arg(long, default_value_t = 0)]
        offset: usize,
        #[arg(long, default_value_t = 5000)]
        timeout_ms: u64,
        #[arg(long,value_enum,default_value_t=Rank::Code)]
        rank: Rank,
    },
    /// Exact syntax label lookup
    Symbol { name: String },
    /// Time resident searches with one warmup and N iterations per worker
    Bench {
        query: String,
        #[arg(long, default_value_t = 30)]
        runs: usize,
        #[arg(long, default_value_t = 1)]
        clients: usize,
    },
}
#[derive(ValueEnum, Clone, Copy)]
enum Rank {
    Code,
    Path,
    Frequency,
    Bm25,
}
fn execute(cli: Cli) -> Result<Value> {
    let dir = &cli.index;
    let t = Instant::now();
    let rebuild = matches!(cli.command, Action::Index { .. });
    let verify = matches!(cli.command, Action::Verify);
    let result = match cli.command {
        Action::Index { root, exclude } | Action::Update { root, exclude } => {
            json!(refresh(&root, dir, cli.threads, &exclude, rebuild)?)
        }
        Action::Compact => json!(compact(dir, cli.threads)?),
        Action::Stats | Action::Verify => {
            let snap = Snapshot::load(dir)?;
            let load_us = t.elapsed().as_micros();
            if verify {
                snap.verify()?;
            }
            let (mut raw, mut encoded, mut symbols, mut bytes) = (0u64, 0usize, 0usize, 0usize);
            for (seg, active) in snap.segments.iter().zip(&snap.active) {
                for (d, &on) in seg.docs.iter().zip(active) {
                    if on {
                        symbols += d.symbols.len();
                        bytes += d.src.text.len();
                    }
                }
                for (p, size) in seg
                    .grams
                    .values()
                    .map(|p| (p, 4))
                    .chain(seg.terms.values().map(|p| (p, 8)))
                {
                    raw += u64::from(p.df) * size;
                    encoded += p.bytes.len();
                }
            }
            json!({"verified":verify,"files":snap.manifest.live.len(),"generation":snap.manifest.generation,"segments":snap.segments.len(),"load_us":load_us,"symbols":symbols,"source_bytes":bytes,"raw_posting_bytes":raw,"encoded_posting_bytes":encoded})
        }
        Action::Search {
            query,
            ignore_case,
            limit,
            offset,
            timeout_ms,
            rank,
        } => {
            let ranking = match rank {
                Rank::Code => Ranking::Code,
                Rank::Frequency => Ranking::Frequency,
                Rank::Path => Ranking::Path,
                Rank::Bm25 => Ranking::Bm25,
            };
            json!(Engine::open(dir, 1)?.search(
                &query,
                &Options {
                    icase: ignore_case,
                    limit,
                    offset,
                    ranking
                },
                Duration::from_millis(timeout_ms),
                &AtomicBool::new(false)
            )?)
        }
        Action::Symbol { name } => {
            ensure!(
                !name
                    .chars()
                    .any(|c| c.is_whitespace() || matches!(c, '(' | ')' | '"')),
                "single name required"
            );
            json!(Engine::open(dir, 1)?.search(
                &format!("symbol:{name}"),
                &Options::default(),
                Duration::from_secs(5),
                &AtomicBool::new(false)
            )?)
        }
        Action::Bench {
            query,
            runs,
            clients,
        } => {
            ensure!(
                (1..=1000).contains(&runs) && (1..=32).contains(&clients),
                "benchmark budget"
            );
            let engine = Engine::open(dir, clients)?;
            let ask = || {
                engine.search(
                    &query,
                    &Options::default(),
                    Duration::from_secs(10),
                    &AtomicBool::new(false),
                )
            };
            let warm = ask()?;
            let start = Instant::now();
            let mut samples = std::thread::scope(|scope| -> Result<Vec<u128>> {
                let handles: Vec<_> = (0..clients)
                    .map(|_| {
                        scope.spawn(|| {
                            (0..runs)
                                .map(|_| ask().map(|r| r.elapsed_us))
                                .collect::<Result<Vec<_>>>()
                        })
                    })
                    .collect();
                let mut samples = vec![];
                for h in handles {
                    samples.extend(h.join().map_err(|_| anyhow::anyhow!("worker panic"))??)
                }
                Ok(samples)
            })?;
            let qps = samples.len() as f64 / start.elapsed().as_secs_f64();
            samples.sort_unstable();
            json!({"total":warm.total,"candidates":warm.candidates,"samples_us":samples,"qps":qps})
        }
    };
    Ok(result)
}
fn main() {
    let cli = Cli::parse();
    match execute(cli) {
        Ok(v) => println!("{v}"),
        Err(e) => {
            eprintln!("{}", json!({"error":e.to_string()}));
            std::process::exit(1)
        }
    }
}
