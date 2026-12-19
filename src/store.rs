use crate::{index::Segment, posting::decode, scan::digest};
use anyhow::{Context, Result, ensure};
use serde::{Deserialize, Serialize};
use std::{
    collections::BTreeMap,
    fs::{self, File},
    io::{Read, Write},
    path::{Path, PathBuf},
};
const FORMAT: u32 = 2;
const MAX_DISK: u64 = 2 << 30;
#[derive(Serialize, Deserialize, Debug)]
pub struct Manifest {
    pub version: u32,
    pub generation: u64,
    pub root: String,
    pub exclude: Vec<String>,
    pub segments: Vec<String>,
    pub live: BTreeMap<String, usize>,
}
impl Manifest {
    pub(crate) fn new(root: String) -> Self {
        Self {
            version: FORMAT,
            generation: 1,
            root,
            segments: vec![],
            exclude: vec![],
            live: BTreeMap::new(),
        }
    }
    fn check(&self) -> Result<()> {
        ensure!(
            self.version == FORMAT && self.generation > 0,
            "incompatible index"
        );
        ensure!(
            self.segments.len() <= 64
                && self.live.len() <= 50000
                && self.segments.iter().all(|s| valid_key(s))
                && self.live.values().all(|&i| i < self.segments.len()),
            "invalid manifest"
        );
        Ok(())
    }
}
fn valid_key(s: &str) -> bool {
    s.len() == 64 && s.bytes().all(|b| b.is_ascii_hexdigit())
}
pub struct Snapshot {
    pub manifest: Manifest,
    pub segments: Vec<Segment>,
    pub active: Vec<Vec<bool>>,
    pub avg_len: f64,
}
impl Snapshot {
    pub fn load(dir: &Path) -> Result<Self> {
        Store::existing(dir)?.read()
    }
    pub fn verify(&self) -> Result<()> {
        for seg in &self.segments {
            for d in &seg.docs {
                let s = &d.src;
                ensure!(
                    digest(s.text.as_bytes()) == s.hash && digest(s.path.as_bytes()) == s.id,
                    "invalid fingerprint"
                );
                ensure!(
                    d.symbols
                        .iter()
                        .all(|sym| s.text.get(sym.start..sym.end).is_some()),
                    "invalid ranges"
                );
            }
            for (p, terms) in seg
                .grams
                .values()
                .map(|p| (p, false))
                .chain(seg.terms.values().map(|p| (p, true)))
            {
                let (ids, _) = decode(&p.bytes, terms)?;
                ensure!(
                    ids.len() == p.df as usize
                        && ids.last().is_some_and(|&i| (i as usize) < seg.docs.len()),
                    "bad posting"
                );
            }
        }
        Ok(())
    }
}
pub(crate) struct Store {
    dir: PathBuf,
    _lock: File,
}
fn bounded(path: &Path, max: u64) -> Result<Vec<u8>> {
    let md = path.symlink_metadata()?;
    ensure!(md.is_file() && md.len() <= max, "invalid index object");
    let mut buf = Vec::with_capacity(md.len() as usize);
    File::open(path)?.take(max + 1).read_to_end(&mut buf)?;
    ensure!(buf.len() as u64 <= max, "object limit");
    Ok(buf)
}
impl Store {
    pub(crate) fn open(dir: &Path) -> Result<Self> {
        if !dir.try_exists()? {
            let mut builder = fs::DirBuilder::new();
            #[cfg(unix)]
            {
                use std::os::unix::fs::DirBuilderExt;
                builder.mode(0o700);
            }
            builder.create(dir)?;
        }
        ensure!(dir.symlink_metadata()?.is_dir(), "unsafe index location");
        let marker = dir.join(".siftline");
        if !marker.try_exists()? {
            ensure!(
                dir.read_dir()?.next().is_none(),
                "index directory must be empty"
            );
            File::create_new(dir.join(".gitignore"))?.write_all(b"*\n")?;
            File::create_new(&marker)?;
        }
        Self::existing(dir)
    }
    pub(crate) fn existing(dir: &Path) -> Result<Self> {
        let marker = dir.join(".siftline");
        ensure!(
            dir.symlink_metadata()?.is_dir() && marker.symlink_metadata()?.is_file(),
            "invalid store"
        );
        let lock = File::options().read(true).write(true).open(marker)?;
        lock.lock()?;
        Ok(Self {
            dir: dir.to_owned(),
            _lock: lock,
        })
    }
    pub(crate) fn initialized(&self) -> Result<bool> {
        Ok(self.dir.join("CURRENT").try_exists()?)
    }
    fn atomic(&self, name: &str, bytes: &[u8]) -> Result<()> {
        let mut file = tempfile::NamedTempFile::new_in(&self.dir)?;
        file.write_all(bytes)?;
        file.as_file().sync_all()?;
        file.persist(self.dir.join(name))?;
        File::open(&self.dir)?.sync_all()?;
        Ok(())
    }
    pub(crate) fn write(&self, s: &Segment) -> Result<String> {
        let b = rmp_serde::to_vec(s)?;
        let key = digest(&b);
        let used = self.dir.read_dir()?.try_fold(0u64, |n, f| {
            std::io::Result::Ok(n.saturating_add(f?.metadata()?.len()))
        })?;
        ensure!(
            used.saturating_add(b.len() as u64) <= MAX_DISK,
            "disk budget"
        );
        self.atomic(&format!("{key}.seg"), &b)?;
        Ok(key)
    }
    pub(crate) fn publish(&self, m: &Manifest) -> Result<()> {
        m.check()?;
        let b = serde_json::to_vec(m)?;
        ensure!(b.len() <= 16 << 20, "manifest budget");
        let mut buf = digest(&b).into_bytes();
        buf.extend(b);
        self.atomic("CURRENT", &buf)
    }
    pub(crate) fn cleanup(&self, m: &Manifest) -> Result<()> {
        for e in self.dir.read_dir()? {
            let e = e?;
            let name = e.file_name();
            let s = name.to_string_lossy();
            if let Some(key) = s.strip_suffix(".seg")
                && valid_key(key)
                && !m.segments.iter().any(|k| k == key)
                && e.file_type()?.is_file()
            {
                fs::remove_file(e.path())?;
            }
        }
        Ok(())
    }
    pub(crate) fn read(&self) -> Result<Snapshot> {
        let b = bounded(&self.dir.join("CURRENT"), (16 << 20) + 64)?;
        let (hash, data) = b.split_at_checked(64).context("missing digest")?;
        ensure!(digest(data).as_bytes() == hash, "damaged manifest");
        let m: Manifest = serde_json::from_slice(data)?;
        m.check()?;
        let (mut segments, mut active, mut live, mut total, mut remaining) =
            (vec![], vec![], 0, 0u64, MAX_DISK);
        for (i, key) in m.segments.iter().enumerate() {
            let b = bounded(&self.dir.join(format!("{key}.seg")), remaining)?;
            remaining -= b.len() as u64;
            ensure!(digest(&b) == *key, "damaged segment");
            let s: Segment = rmp_serde::from_slice(&b)?;
            ensure!(
                s.docs.windows(2).all(|p| p[0].src.path < p[1].src.path),
                "unsorted docs"
            );
            ensure!(
                s.docs.len() <= 50_000
                    && s.docs
                        .iter()
                        .all(|d| d.src.text.len() <= crate::scan::MAX_FILE
                            && d.symbols.iter().all(|sym| d
                                .src
                                .text
                                .get(sym.start..sym.end)
                                .is_some())),
                "invalid document or symbol range"
            );
            active.push(
                s.docs
                    .iter()
                    .map(|d| {
                        let yes = m.live.get(&d.src.path) == Some(&i);
                        if yes {
                            live += 1;
                            total += u64::from(d.len)
                        }
                        yes
                    })
                    .collect(),
            );
            segments.push(s);
        }
        ensure!(live == m.live.len(), "missing documents");
        Ok(Snapshot {
            manifest: m,
            active,
            segments,
            avg_len: (total as f64 / live.max(1) as f64).max(1.),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn damaged_ranges() -> Result<()> {
        let t = tempfile::tempdir()?;
        let db = Store::open(t.path())?;
        let mut s = crate::index::build(
            vec![crate::scan::Source::new("x.rs".into(), "fn x(){}".into())],
            1,
        )?;
        s.docs[0].symbols[0].start = usize::MAX;
        let mut m = Manifest::new("root".into());
        m.segments.push(db.write(&s)?);
        m.live.insert("x.rs".into(), 0);
        db.publish(&m)?;
        assert!(db.read().is_err());
        Ok(())
    }
    #[test]
    fn recovery() -> Result<()> {
        let t = tempfile::tempdir()?;
        let db = Store::open(t.path())?;
        let s = crate::index::build(vec![crate::scan::Source::new("a".into(), "foo".into())], 1)?;
        let key = db.write(&s)?;
        assert!(db.read().is_err());
        let mut m = Manifest::new("root".into());
        m.segments.push(key.clone());
        m.live.insert("a".into(), 0);
        db.publish(&m)?;
        db.read()?.verify()?;
        std::fs::write(t.path().join("partial"), "incomplete")?;
        assert_eq!(db.read()?.manifest.live.len(), 1);
        m.version = 77;
        assert!(db.publish(&m).is_err());
        let incompatible = serde_json::to_vec(&m)?;
        db.atomic(
            "CURRENT",
            &[digest(&incompatible).into_bytes(), incompatible].concat(),
        )?;
        assert!(db.read().is_err());
        m.version = FORMAT;
        db.publish(&m)?;
        std::fs::write(t.path().join(format!("{key}.seg")), b"bad")?;
        assert!(db.read().is_err());
        std::fs::write(t.path().join("CURRENT"), b"broken")?;
        assert!(db.read().is_err());
        Ok(())
    }
}
