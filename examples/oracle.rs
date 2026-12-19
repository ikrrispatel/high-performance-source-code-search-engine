//! Independent filesystem enumeration and hand-specified predicates. Run only on the prepared corpus.
use anyhow::{Result, ensure};
use serde_json::json;
use siftline::{query::parse, search::retrieve, store::Snapshot};
use std::{collections::BTreeSet, fs, path::Path, process::Command};
fn visit(base: &Path, dir: &Path, docs: &mut Vec<(String, String)>) -> Result<()> {
    for f in fs::read_dir(dir)? {
        let f = f?;
        let p = f.path();
        let t = f.file_type()?;
        if t.is_dir() {
            visit(base, &p, docs)?
        } else if t.is_file() {
            docs.push((
                p.strip_prefix(base)?.to_string_lossy().into_owned(),
                fs::read_to_string(p)?,
            ))
        }
    }
    Ok(())
}
use clap::Parser;
#[derive(Parser)]
struct Args {
    source: std::path::PathBuf,
    store: std::path::PathBuf,
}
fn main() -> Result<()> {
    let args = Args::parse();
    let root = Path::new(&args.source);
    let snap = Snapshot::load(Path::new(&args.store))?;
    let mut docs = vec![];
    visit(root, root, &mut docs)?;
    ensure!(docs.len() == snap.manifest.live.len());
    let mut reports = vec![];
    for (k, q) in [
        "return",
        "SearcherBuilder",
        "東京",
        "zz__absent_84",
        "fn",
        "RegexSet",
        "aaa",
        "TestSuite",
        "ReactiveEffect",
        "δ",
        r#""pub struct""#,
        "/fn\\s+[a-z_]+/",
        "/(?:class|struct)\\s+Test/",
        "/a[bc]?/",
        "/foo.*bar/",
        "/^(foo)?$/",
        "/\\d+\\.\\d+/",
        "lang:rust AND impl",
        "repo:go AND NOT import",
        "(struct OR class) AND NOT TODO",
        "path:regex AND term:pub",
        "symbol:SearcherBuilder",
        "regexp",
    ]
    .iter()
    .enumerate()
    {
        let re = if (11..17).contains(&k) {
            Some(regex::Regex::new(&q[1..q.len() - 1])?)
        } else {
            None
        };
        let expected: BTreeSet<_> = docs
            .iter()
            .filter(|(p, t)| match k {
                10 => t.contains("pub struct"),
                11..=16 => re.as_ref().unwrap().is_match(t),
                17 => p.ends_with(".rs") && t.contains("impl"),
                18 => p.starts_with("go/") && !t.contains("import"),
                19 => (t.contains("struct") || t.contains("class")) && !t.contains("TODO"),
                20 => {
                    p.contains("regex")
                        && t.split(|c: char| !(c.is_alphanumeric() || c == '_'))
                            .any(|x| x == "pub")
                }
                21 => p == "ripgrep/crates/searcher/src/searcher/mod.rs",
                22 => t.to_ascii_lowercase().contains("regexp"),
                _ => t.contains(*q),
            })
            .map(|(p, _)| p.as_str())
            .collect();
        if k < 10 {
            let out = Command::new("rg")
                .current_dir(root)
                .args([
                    "--no-config",
                    "--no-ignore",
                    "--hidden",
                    "-l",
                    "-F",
                    "--",
                    q,
                    ".",
                ])
                .output()?;
            ensure!(matches!(out.status.code(), Some(0 | 1)));
            let paths = String::from_utf8(out.stdout)?;
            let rg: BTreeSet<_> = paths.lines().map(|p| p.trim_start_matches("./")).collect();
            ensure!(rg == expected, "rg mismatch {q}");
        }
        let e = parse(q, k == 22)?;
        let mut got = BTreeSet::new();
        let mut candidates = 0;
        for (seg, mask) in snap.segments.iter().zip(&snap.active) {
            let (rows, n) = retrieve(seg, mask, &e, &|| Ok(()))?;
            candidates += n;
            for (i, _) in rows {
                ensure!(got.insert(seg.docs[i].src.path.as_str()));
            }
        }
        let fp = got.difference(&expected).count();
        let misses = expected.difference(&got).count();
        reports.push(json!({"q":q,"insensitive":k==22,"total":got.len(),"fp":fp,"fn":misses,"candidates":candidates,"rg":k<10}));
        ensure!(fp + misses == 0, "mismatch {q} fp {fp} fn {misses}");
    }
    println!("{}", serde_json::to_string_pretty(&reports)?);
    Ok(())
}
