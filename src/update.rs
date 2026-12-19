use crate::{
    index::build,
    scan::{Source, digest, scan},
    store::{Manifest, Store},
};
use anyhow::{Context, Result, ensure};
use serde::Serialize;
use std::{
    collections::{HashMap, HashSet},
    path::Path,
};
#[derive(Serialize)]
pub struct Change {
    pub indexed: usize,
    pub deleted: usize,
    pub skipped: usize,
    pub files: usize,
    pub generation: u64,
    pub segments: usize,
}
pub fn refresh(
    root: &Path,
    dir: &Path,
    threads: usize,
    exclude: &[String],
    rebuild: bool,
) -> Result<Change> {
    let canonical = root.canonicalize()?;
    ensure!(!root.symlink_metadata()?.is_symlink(), "symlink root");
    let destination = if dir.try_exists()? {
        dir.canonicalize()?
    } else {
        let parent = dir
            .parent()
            .filter(|p| !p.as_os_str().is_empty())
            .unwrap_or(Path::new("."));
        parent
            .canonicalize()?
            .join(dir.file_name().context("index path")?)
    };
    ensure!(
        !destination.starts_with(&canonical) && !canonical.starts_with(&destination),
        "keep index separate from source"
    );
    let root_key = digest(canonical.as_os_str().as_encoded_bytes());
    let db = Store::open(dir)?;
    let old = if db.initialized()? {
        Some(db.read()?)
    } else {
        None
    };
    let mut m = Manifest::new(root_key);
    m.exclude = exclude.to_vec();
    let mut hashes = HashMap::new();
    if let Some(ref snap) = old {
        ensure!(snap.manifest.root == m.root, "root mismatch");
        m.generation = snap
            .manifest
            .generation
            .checked_add(1)
            .context("generation limit")?;
        if !rebuild {
            ensure!(
                exclude.is_empty() || exclude == snap.manifest.exclude,
                "change exclusions with an explicit rebuild"
            );
            m.exclude = snap.manifest.exclude.clone();
            m.segments = snap.manifest.segments.clone();
            for (i, seg) in snap.segments.iter().enumerate() {
                for (d, &active) in seg.docs.iter().zip(&snap.active[i]) {
                    if active {
                        hashes.insert(d.src.path.as_str(), (i, d.src.hash.as_str()));
                    }
                }
            }
        }
    }
    let inv = scan(root, &m.exclude)?;
    let mut delta = vec![];
    let paths: HashSet<_> = inv.files.iter().map(|s| s.path.as_str()).collect();
    let deleted = old.as_ref().map_or(0, |o| {
        o.manifest
            .live
            .keys()
            .filter(|k| !paths.contains(k.as_str()))
            .count()
    });
    for src in inv.files {
        if let Some(&(i, h)) = hashes.get(src.path.as_str())
            && h == src.hash
        {
            m.live.insert(src.path, i);
        } else {
            delta.push(src);
        }
    }
    if delta.is_empty() && deleted == 0 && old.is_some() && !rebuild {
        m.generation -= 1;
    }
    drop(old);
    finish(&db, m, delta, threads, deleted, inv.skipped)
}
fn finish(
    db: &Store,
    mut m: Manifest,
    delta: Vec<Source>,
    threads: usize,
    deleted: usize,
    skipped: usize,
) -> Result<Change> {
    let indexed = delta.len();
    // Retire segments with no surviving paths before publishing the delta.
    let mut remap = vec![None; m.segments.len()];
    let mut live_keys = vec![];
    for i in m.live.values_mut() {
        *i = *remap[*i].get_or_insert_with(|| {
            live_keys.push(m.segments[*i].clone());
            live_keys.len() - 1
        });
    }
    m.segments = live_keys;
    if !delta.is_empty() {
        ensure!(
            m.segments.len() < 64,
            "compact before adding a 65th segment"
        );
        let s = build(delta, threads)?;
        for d in &s.docs {
            m.live.insert(d.src.path.clone(), m.segments.len());
        }
        m.segments.push(db.write(&s)?);
    }
    db.publish(&m)?;
    db.cleanup(&m)?;
    Ok(Change {
        indexed,
        deleted,
        skipped,
        files: m.live.len(),
        generation: m.generation,
        segments: m.segments.len(),
    })
}
pub fn compact(dir: &Path, threads: usize) -> Result<Change> {
    let db = Store::existing(dir)?;
    let old = db.read()?;
    let mut m = Manifest::new(old.manifest.root);
    m.exclude = old.manifest.exclude;
    m.generation = old
        .manifest
        .generation
        .checked_add(1)
        .context("generation limit")?;
    let mut sources = vec![];
    for (s, mask) in old.segments.into_iter().zip(old.active) {
        for (d, on) in s.docs.into_iter().zip(mask) {
            if on {
                sources.push(d.src)
            }
        }
    }
    finish(&db, m, sources, threads, 0, 0)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::store::Snapshot;
    use std::fs;
    #[test]
    fn changes() -> Result<()> {
        let t = tempfile::tempdir()?;
        let r = t.path().join("src");
        fs::create_dir(&r)?;
        let db = t.path().join("idx");
        let run = || refresh(&r, &db, 2, &[], false);
        fs::write(r.join("a"), "old")?;
        fs::write(r.join("b"), "keep")?;
        assert_eq!(run()?.indexed, 2);
        let old = Snapshot::load(&db)?;
        assert_eq!(run()?.indexed, 0);
        fs::write(r.join("a"), "new")?;
        assert_eq!(run()?.indexed, 1);
        fs::rename(r.join("b"), r.join("c"))?;
        assert_eq!(run()?.deleted, 1);
        fs::remove_file(r.join("a"))?;
        run()?;
        compact(&db, 2)?;
        let new = Snapshot::load(&db)?;
        assert_eq!(new.segments.len(), 1);
        assert_eq!(new.segments[0].docs[0].src.path, "c");
        assert_eq!(old.segments[0].docs[0].src.text, "old");
        assert!(refresh(&r, &r.join("bad"), 1, &[], false).is_err());
        Ok(())
    }
}
