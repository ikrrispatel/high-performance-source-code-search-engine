use anyhow::{Context, Result, ensure};
use serde::{Deserialize, Serialize};
use std::cmp::Ordering;
#[derive(Debug, PartialEq, Serialize, Deserialize, Default)]
pub struct List {
    pub df: u32,
    #[serde(with = "serde_bytes")]
    pub bytes: Vec<u8>,
}
pub fn put(mut x: u32, b: &mut Vec<u8>) {
    while x >= 128 {
        b.push(x as u8 | 128);
        x >>= 7
    }
    b.push(x as u8)
}
fn get(b: &mut &[u8]) -> Result<u32> {
    let mut x = 0;
    for i in 0..5 {
        let (&v, rest) = b.split_first().context("truncated posting")?;
        *b = rest;
        ensure!(i < 4 || v < 16, "overlong posting");
        x |= u32::from(v & 127) << (i * 7);
        if v < 128 {
            ensure!(i == 0 || v != 0, "noncanonical");
            return Ok(x);
        }
    }
    anyhow::bail!("overflow")
}
pub fn decode(mut b: &[u8], terms: bool) -> Result<(Vec<u32>, Vec<u32>)> {
    let (mut ids, mut counts, mut id) = (Vec::new(), Vec::new(), 0u32);
    while !b.is_empty() {
        let gap = get(&mut b)?;
        ensure!(ids.is_empty() || gap > 0, "duplicate id");
        id = id.checked_add(gap).context("posting overflow")?;
        ids.push(id);
        if terms {
            let tf = get(&mut b)?;
            ensure!(tf > 0, "zero tf");
            counts.push(tf);
        }
    }
    Ok((ids, counts))
}
impl List {
    pub fn from_sorted(rows: &[(u32, u32)], terms: bool) -> Self {
        let mut last = 0;
        let mut bytes = Vec::with_capacity(rows.len());
        for &(id, tf) in rows {
            put(id - last, &mut bytes);
            if terms {
                put(tf, &mut bytes)
            }
            last = id;
        }
        Self {
            df: rows.len() as u32,
            bytes,
        }
    }
}
pub fn union(a: &[u32], b: &[u32]) -> Vec<u32> {
    merge(a, b, true)
}
pub fn intersect(a: &[u32], b: &[u32]) -> Vec<u32> {
    merge(a, b, false)
}
fn merge(mut a: &[u32], mut b: &[u32], all: bool) -> Vec<u32> {
    let mut out = Vec::new();
    while let (Some(&x), Some(&y)) = (a.first(), b.first()) {
        match x.cmp(&y) {
            Ordering::Equal => {
                out.push(x);
                a = &a[1..];
                b = &b[1..]
            }
            Ordering::Less => {
                if all {
                    out.push(x)
                }
                a = &a[1..]
            }
            Ordering::Greater => {
                if all {
                    out.push(y)
                }
                b = &b[1..]
            }
        }
    }
    if all {
        out.extend_from_slice(a);
        out.extend_from_slice(b)
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use proptest::prelude::*;
    proptest! {#[test]fn roundtrip(ids in proptest::collection::btree_set(0u32..1000000,0..300)){let mut buf=Vec::new();let mut prev=0;for &i in &ids{put(i-prev,&mut buf);prev=i;}prop_assert_eq!(decode(&buf,false).unwrap().0,ids.into_iter().collect::<Vec<_>>());}}
    #[test]
    fn algebra() {
        assert_eq!(intersect(&[1, 3, 5], &[2, 3, 5]), [3, 5]);
        assert_eq!(union(&[1, 3], &[2, 3]), [1, 2, 3]);
        for bad in [
            vec![128],
            vec![255; 6],
            vec![1, 0],
            vec![255, 255, 255, 255, 16],
        ] {
            assert!(decode(&bad, false).is_err());
        }
    }
}
