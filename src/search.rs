use crate::{
    index::{Doc, Segment, grams, tokens},
    posting::{decode, intersect, union},
    query::Expr,
};
use anyhow::{Result, ensure};
use std::ops::Range;
type Check<'a> = dyn Fn() -> Result<()> + Sync + 'a;
type Found = Vec<(usize, Range<usize>)>;
// None is the universal set. An empty vector proves absence.
fn plan(seg: &Segment, e: &Expr, check: &Check) -> Result<Option<Vec<u32>>> {
    check()?;
    let needle = match e {
        Expr::Literal(s, None) | Expr::Symbol(s) => s.as_bytes(),
        Expr::Pattern(_, s) => s,
        Expr::Term(t) => {
            return Ok(Some(match seg.terms.get(t) {
                Some(p) => decode(&p.bytes, true)?.0,
                None => vec![],
            }));
        }
        Expr::And(a, b) | Expr::Or(a, b) => {
            let and = matches!(e, Expr::And(..));
            let x = plan(seg, a, check)?;
            if !and && x.is_none() || and && x.as_ref().is_some_and(Vec::is_empty) {
                return Ok(x);
            }
            let y = plan(seg, b, check)?;
            return Ok(match (x, y) {
                (Some(l), Some(r)) => Some(if and {
                    intersect(&l, &r)
                } else {
                    union(&l, &r)
                }),
                (l, r) if and => l.or(r),
                _ => None,
            });
        }
        _ => return Ok(None),
    };
    let mut keys: Vec<_> = grams(needle).collect();
    keys.sort_unstable();
    keys.dedup();
    let mut lists = vec![];
    for g in keys {
        let Some(p) = seg.grams.get(&g) else {
            return Ok(Some(vec![]));
        };
        lists.push(p)
    }
    lists.sort_unstable_by_key(|p| p.df);
    let mut out: Option<Vec<u32>> = None;
    for p in lists {
        // Broad postings can cost more to decode than verifying the remaining files.
        // Dropping a conjunct only enlarges the candidate set.
        if out.as_ref().is_some_and(|v| p.df as usize > 16 * v.len()) {
            break;
        }
        check()?;
        let ids = decode(&p.bytes, false)?.0;
        let rest = match out {
            Some(left) => intersect(&left, &ids),
            None => ids,
        };
        if rest.is_empty() {
            return Ok(Some(rest));
        }
        out = Some(rest)
    }
    Ok(out)
}
pub fn verify(d: &Doc, e: &Expr) -> Option<Range<usize>> {
    let t = &d.src.text;
    match e {
        Expr::Literal(s, None) => t.find(s).map(|i| i..i + s.len()),
        Expr::Literal(_, Some(re)) | Expr::Pattern(re, _) => re.find(t).map(|m| m.range()),
        Expr::Term(s) => tokens(t).find(|v| v == s).map(|word| {
            let i = word.as_ptr() as usize - t.as_ptr() as usize;
            i..i + word.len()
        }),
        Expr::Lang(l) => (d.src.lang == *l).then_some(0..0),
        Expr::Path(p) => d.src.path.contains(p).then_some(0..0),
        Expr::Repo(r) => (d.src.path.split('/').next() == Some(r)).then_some(0..0),
        Expr::Symbol(s) => d
            .symbols
            .iter()
            .find(|sym| sym.name == *s)
            .map(|sym| sym.start..sym.end),
        Expr::Not(sub) => verify(d, sub).is_none().then_some(0..0),
        Expr::And(a, b) => {
            let first = verify(d, a)?;
            let second = verify(d, b)?;
            Some(if first.is_empty() { second } else { first })
        }
        Expr::Or(a, b) => verify(d, a).or_else(|| verify(d, b)),
    }
}
pub fn retrieve(seg: &Segment, active: &[bool], e: &Expr, check: &Check) -> Result<(Found, usize)> {
    ensure!(active.len() == seg.docs.len(), "wrong mask");
    let ids = plan(seg, e, check)?.unwrap_or_else(|| (0..seg.docs.len() as u32).collect());
    let mut found = Vec::new();
    let mut candidates = 0;
    for id in ids {
        let i = id as usize;
        ensure!(i < active.len(), "invalid id");
        if active[i] {
            check()?;
            candidates += 1;
            if let Some(span) = verify(&seg.docs[i], e) {
                ensure!(seg.docs[i].src.text.get(span.clone()).is_some(), "bad span");
                found.push((i, span))
            }
        }
    }
    Ok((found, candidates))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{index::build, query::parse, scan::Source};
    #[test]
    fn conditions() -> Result<()> {
        let seg = build(
            ["abcxxxbcdy", "abcd", "東京 Δ", ""]
                .into_iter()
                .enumerate()
                .map(|(i, t)| Source::new(format!("r/{i}"), t.into()))
                .collect(),
            2,
        )?;
        for (q, expect) in [
            ("abcd", vec![1]),
            ("NOT abcd", vec![0, 2, 3]),
            ("東京 OR x", vec![0, 2]),
            ("term:abcd AND repo:r", vec![1]),
            ("/abc.*y/", vec![0]),
            ("/(z|Δ)/", vec![2]),
            ("path:1 OR path:2 AND lang:text", vec![1, 2]),
        ] {
            let e = parse(q, false)?;
            let (ids, _) = retrieve(&seg, &[true; 4], &e, &|| Ok(()))?;
            assert_eq!(ids.iter().map(|v| v.0).collect::<Vec<_>>(), expect, "{q}");
        }
        assert!(verify(&seg.docs[2], &parse("δ", true)?).is_some());
        Ok(())
    }
}
