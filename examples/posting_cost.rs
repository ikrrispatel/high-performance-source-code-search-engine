//! Same intersection and literal verifier over a prepared single-segment store.
use anyhow::{Result, ensure};
use clap::Parser;
use siftline::{
    index::grams,
    posting::{decode, intersect},
    store::Snapshot,
};
use std::{hint::black_box, path::Path, time::Instant};
#[derive(Parser)]
struct Args {
    store: std::path::PathBuf,
}
fn main() -> Result<()> {
    let path = Args::parse().store;
    let snap = Snapshot::load(Path::new(&path))?;
    ensure!(snap.segments.len() == 1 && snap.active[0].iter().all(|&x| x));
    let seg = &snap.segments[0];
    let mut output = vec![];
    for q in ["SearcherBuilder", "return", "TestSuite"] {
        let mut keys: Vec<_> = grams(q.as_bytes()).collect();
        keys.sort_unstable();
        keys.dedup();
        let mut lists: Vec<_> = keys.iter().map(|k| &seg.grams[k]).collect();
        lists.sort_unstable_by_key(|p| p.df);
        let fixed: Vec<_> = lists
            .iter()
            .map(|p| decode(&p.bytes, false).map(|d| d.0))
            .collect::<Result<_>>()?;
        let lookup = |encoded| -> Result<Vec<u32>> {
            let mut out: Option<Vec<u32>> = None;
            for (i, p) in lists.iter().enumerate() {
                if out.as_ref().is_some_and(|v| p.df as usize > 16 * v.len()) {
                    break;
                }
                let ids = if encoded {
                    decode(&p.bytes, false)?.0
                } else {
                    fixed[i].clone()
                };
                out = Some(if let Some(ref prev) = out {
                    intersect(prev, &ids)
                } else {
                    ids
                });
            }
            let mut survivors = out.unwrap_or_default();
            survivors.retain(|&i| seg.docs[i as usize].src.text.contains(black_box(q)));
            Ok(survivors)
        };
        let expected = lookup(false)?;
        ensure!(expected == lookup(true)?);
        let mut samples = [vec![], vec![]];
        for n in 0..200 {
            for i in [n % 2, 1 - n % 2] {
                let t = Instant::now();
                let got = lookup(i == 1)?;
                samples[i].push(t.elapsed().as_nanos());
                ensure!(got == expected)
            }
        }
        for v in &mut samples {
            v.sort_unstable();
        }
        output.push(serde_json::json!({"q":q,"hits":expected.len(),"raw_ns":samples[0],"encoded_ns":samples[1]}));
    }
    println!("{}", serde_json::to_string_pretty(&output)?);
    Ok(())
}
