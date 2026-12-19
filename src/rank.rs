use crate::{
    index::tokens,
    posting::decode,
    query::{Expr, parse},
    search::retrieve,
    store::Snapshot,
};
use anyhow::{Result, ensure};
use serde::Serialize;
use std::{
    collections::{BTreeSet, HashMap},
    time::Instant,
};
#[derive(Clone, Copy, Default)]
pub enum Ranking {
    Path,
    Frequency,
    Bm25,
    #[default]
    Code,
}
#[derive(Clone)]
pub struct Options {
    pub offset: usize,
    pub limit: usize,
    pub icase: bool,
    pub ranking: Ranking,
}
impl Default for Options {
    fn default() -> Self {
        Self {
            offset: 0,
            limit: 20,
            icase: false,
            ranking: Ranking::Code,
        }
    }
}
#[derive(Serialize, Debug)]
pub struct Hit {
    pub path: String,
    pub language: String,
    pub id: String,
    pub score: f64,
    pub line: usize,
    pub start: usize,
    pub end: usize,
    pub excerpt_start: usize,
    pub excerpt: String,
}
#[derive(Serialize, Debug)]
pub struct Results {
    pub generation: u64,
    pub candidates: usize,
    pub total: usize,
    pub elapsed_us: u128,
    pub hits: Vec<Hit>,
}
fn words<'a>(e: &'a Expr, set: &mut BTreeSet<&'a str>) {
    match e {
        Expr::Literal(s, _) | Expr::Term(s) | Expr::Symbol(s) => set.extend(tokens(s)),
        Expr::And(a, b) | Expr::Or(a, b) => {
            words(a, set);
            words(b, set)
        }
        _ => {}
    }
}
pub fn run(
    snap: &Snapshot,
    q: &str,
    opts: &Options,
    check: &(dyn Fn() -> Result<()> + Sync),
) -> Result<Results> {
    let start = Instant::now();
    check()?;
    ensure!((1..=1000).contains(&opts.limit), "limit outside 1..1000");
    let e = parse(q, opts.icase)?;
    let mut candidates = 0;
    let mut rows = vec![];
    for (si, seg) in snap.segments.iter().enumerate() {
        let (found, count) = retrieve(seg, &snap.active[si], &e, check)?;
        candidates += count;
        for (i, span) in found {
            rows.push((si, i, &seg.docs[i], span, 0f64))
        }
    }
    let mut terms = BTreeSet::new();
    words(&e, &mut terms);
    if !rows.is_empty() && !matches!(opts.ranking, Ranking::Path) {
        for word in terms.into_iter().take(32) {
            check()?;
            let mut tf = HashMap::new();
            for (si, seg) in snap.segments.iter().enumerate() {
                if let Some(list) = seg.terms.get(word) {
                    let (ids, counts) = decode(&list.bytes, true)?;
                    for (id, n) in ids.into_iter().zip(counts) {
                        let id = id as usize;
                        if snap.active[si].get(id) == Some(&true) {
                            tf.insert((si, id), n);
                        }
                    }
                }
            }
            let idf = ((snap.manifest.live.len() as f64 + 1.) / (tf.len() as f64 + 0.5)).ln();
            for (si, i, d, _, score) in &mut rows {
                let f = f64::from(*tf.get(&(*si, *i)).unwrap_or(&0));
                if matches!(opts.ranking, Ranking::Frequency) {
                    *score += f;
                    continue;
                }
                let scale = 1.2 * (0.25 + 0.75 * d.len as f64 / snap.avg_len);
                *score += idf * f * 2.2 / (f + scale);
                if matches!(opts.ranking, Ranking::Code) {
                    if d.symbols
                        .iter()
                        .any(|s| s.kind != "import" && s.name == word)
                    {
                        *score += 5.;
                    }
                    if d.src.path.contains(word) {
                        *score += 1.;
                    }
                }
            }
        }
    }
    check()?;
    rows.sort_unstable_by(|a, b| {
        b.4.total_cmp(&a.4)
            .then_with(|| a.2.src.path.cmp(&b.2.src.path))
    });
    let total = rows.len();
    let hits = rows
        .into_iter()
        .skip(opts.offset)
        .take(opts.limit)
        .map(|(_, _, d, r, score)| {
            let t = &d.src.text;
            let before = &t[..r.start];
            let pos = before
                .rfind('\n')
                .map_or(0, |p| p + 1)
                .max(t.ceil_char_boundary(r.start.saturating_sub(80)));
            let end = t.floor_char_boundary((r.start + 240).min(t.len()));
            let excerpt = t[pos..end].split('\n').next().unwrap_or("").into();
            Hit {
                path: d.src.path.clone(),
                id: d.src.id.clone(),
                language: d.src.lang.clone(),
                line: 1 + before.bytes().filter(|&b| b == b'\n').count(),
                score,
                start: r.start,
                end: r.end,
                excerpt_start: pos,
                excerpt,
            }
        })
        .collect();
    check()?;
    Ok(Results {
        generation: snap.manifest.generation,
        candidates,
        total,
        elapsed_us: start.elapsed().as_micros(),
        hits,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn order() -> Result<()> {
        use crate::update::refresh;
        let t = tempfile::tempdir()?;
        let r = t.path().join("r");
        let db = t.path().join("db");
        std::fs::create_dir(&r)?;
        for (n, s) in [
            ("a.rs", "demo();"),
            ("b.rs", "demo();"),
            ("c.rs", "fn demo(){}"),
        ] {
            std::fs::write(r.join(n), s)?;
        }
        refresh(&r, &db, 1, &[], false)?;
        let snap = Snapshot::load(&db)?;
        let opts = Options::default();
        let res = run(&snap, "demo", &opts, &|| Ok(()))?;
        assert_eq!(res.total, 3);
        assert_eq!(res.hits[0].path, "c.rs");
        assert_eq!(
            run(
                &snap,
                "demo",
                &Options {
                    offset: 1,
                    limit: 1,
                    ..opts
                },
                &|| Ok(())
            )?
            .hits[0]
                .path,
            "a.rs"
        );
        Ok(())
    }
}
