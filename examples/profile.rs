//! Stage probes for a prepared local corpus.
use anyhow::Result;
use clap::Parser;
use siftline::{
    posting::{List, decode},
    scan::scan,
    store::Snapshot,
    syntax::extract,
};
use std::{hint::black_box, path::Path, time::Instant};
#[derive(Parser)]
struct Args {
    source: std::path::PathBuf,
    store: std::path::PathBuf,
}
fn main() -> Result<()> {
    let args = Args::parse();
    let t = Instant::now();
    let inv = scan(Path::new(&args.source), &[])?;
    let scan = t.elapsed().as_secs_f64();
    let mut symbols = 0;
    let mut bytes = 0;
    let t = Instant::now();
    for s in inv
        .files
        .iter()
        .filter(|s| matches!(s.lang.as_str(), "java" | "python" | "go" | "rust"))
    {
        symbols += extract(&s.lang, &s.text)?.len();
        bytes += s.text.len();
    }
    let parse = t.elapsed().as_secs_f64();
    let snap = Snapshot::load(Path::new(&args.store))?;
    let mut rows = vec![];
    for list in snap.segments[0].grams.values() {
        let (ids, _) = decode(&list.bytes, false)?;
        rows.push(ids.into_iter().map(|x| (x, 1)).collect::<Vec<_>>());
    }
    let t = Instant::now();
    let raw: Vec<Vec<u32>> = rows
        .iter()
        .map(|v| v.iter().map(|x| x.0).collect())
        .collect();
    let a = t.elapsed().as_micros();
    let t = Instant::now();
    let enc: Vec<_> = rows.iter().map(|v| List::from_sorted(v, false)).collect();
    let b = t.elapsed().as_micros();
    let t = Instant::now();
    let mut count = 0;
    for v in &raw {
        count += black_box(v).iter().map(|&x| x as u64).sum::<u64>();
    }
    let c = t.elapsed().as_micros();
    let t = Instant::now();
    let mut check = 0;
    for v in &enc {
        check += decode(&v.bytes, false)?
            .0
            .iter()
            .map(|&x| x as u64)
            .sum::<u64>();
    }
    let d = t.elapsed().as_micros();
    assert_eq!(count, check);
    println!(
        "{}",
        serde_json::json!({"scan_s":scan,"parse_s":parse,"parsed_bytes":bytes,"symbols":symbols,"raw_build_us":a,"encoded_build_us":b,"raw_sum_us":c,"decode_sum_us":d,"gram_raw":raw.iter().map(|v|4*v.len()).sum::<usize>(),"gram_encoded":enc.iter().map(|v|v.bytes.len()).sum::<usize>()})
    );
    Ok(())
}
