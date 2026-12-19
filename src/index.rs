use crate::{
    posting::List,
    scan::{MAX_BYTES, MAX_FILE, Source},
    syntax::{Symbol, extract},
};
use anyhow::{Result, ensure};
use rayon::prelude::*;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashMap, HashSet};
#[derive(Serialize, Deserialize, Debug, PartialEq)]
pub struct Doc {
    pub src: Source,
    pub symbols: Vec<Symbol>,
    pub len: u32,
}
#[derive(Serialize, Deserialize, Debug, PartialEq)]
pub struct Segment {
    pub docs: Vec<Doc>,
    pub grams: BTreeMap<u32, List>,
    pub terms: BTreeMap<String, List>,
}
pub fn grams(bytes: &[u8]) -> impl Iterator<Item = u32> + '_ {
    bytes
        .windows(3)
        .map(|w| u32::from_be_bytes([0, w[0], w[1], w[2]]))
}
pub fn tokens(text: &str) -> impl Iterator<Item = &str> {
    text.split(|c: char| !c.is_alphanumeric() && c != '_')
        .filter(|s| !s.is_empty() && s.len() <= 128)
}
struct Features<'a> {
    symbols: Vec<Symbol>,
    grams: HashSet<u32>,
    tf: HashMap<&'a str, u32>,
}
fn features(s: &Source) -> Result<Features<'_>> {
    let mut tf = HashMap::new();
    for token in tokens(&s.text) {
        *tf.entry(token).or_default() += 1
    }
    Ok(Features {
        symbols: extract(&s.lang, &s.text)?,
        grams: grams(s.text.as_bytes()).collect(),
        tf,
    })
}
pub fn build(mut sources: Vec<Source>, threads: usize) -> Result<Segment> {
    ensure!((1..=32).contains(&threads), "threads outside 1..32");
    ensure!(
        sources.len() <= 50_000
            && sources.iter().all(|s| s.text.len() <= MAX_FILE)
            && sources.iter().map(|s| s.text.len()).sum::<usize>() <= MAX_BYTES,
        "source budget"
    );
    sources.sort_unstable_by(|a, b| a.path.cmp(&b.path));
    ensure!(
        sources.windows(2).all(|p| p[0].path != p[1].path),
        "duplicate path"
    );
    let pool = rayon::ThreadPoolBuilder::new()
        .num_threads(threads)
        .build()?;
    let mut gram_rows: HashMap<u32, Vec<(u32, u32)>> = HashMap::new();
    let mut term_rows: HashMap<String, Vec<(u32, u32)>> = HashMap::new();
    let mut meta = vec![];
    let mut pairs = 0;
    for chunk in sources.chunks(32) {
        let batch: Vec<Features> =
            pool.install(|| chunk.par_iter().map(features).collect::<Result<_>>())?;
        for f in batch {
            pairs += f.tf.len() + f.grams.len();
            ensure!(pairs <= 65_000_000, "posting budget");
            let id = meta.len() as u32;
            meta.push((f.symbols, f.tf.values().sum()));
            for g in f.grams {
                gram_rows.entry(g).or_default().push((id, 1))
            }
            for (word, count) in f.tf {
                if let Some(list) = term_rows.get_mut(word) {
                    list.push((id, count))
                } else {
                    term_rows.insert(word.to_owned(), vec![(id, count)]);
                }
            }
            ensure!(
                term_rows.len() + gram_rows.len() <= 2_000_000,
                "dictionary budget"
            );
        }
    }
    let docs = sources
        .into_iter()
        .zip(meta)
        .map(|(src, (symbols, len))| Doc { src, symbols, len })
        .collect();
    let grams = gram_rows
        .into_iter()
        .map(|(g, v)| (g, List::from_sorted(&v, false)))
        .collect();
    let terms = term_rows
        .into_iter()
        .map(|(s, v)| (s, List::from_sorted(&v, true)))
        .collect();
    Ok(Segment { docs, grams, terms })
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn deterministic() -> Result<()> {
        let run = |t| {
            build(
                vec![
                    Source::new("a".into(), "aaaa aaaa πλ".into()),
                    Source::new("z".into(), "aaaa".into()),
                ],
                t,
            )
        };
        let s = run(1)?;
        assert_eq!(s, run(4)?);
        assert_eq!(s.grams[&grams(b"aaa").next().unwrap()].df, 2);
        assert_eq!(
            crate::posting::decode(&s.terms["aaaa"].bytes, true)?,
            (vec![0, 1], vec![2, 1])
        );
        assert_eq!(s.terms["πλ"].df, 1);
        assert_eq!(grams(b"ab").count(), 0);
        assert!(run(0).is_err());
        Ok(())
    }
}
