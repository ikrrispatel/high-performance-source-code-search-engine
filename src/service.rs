#[cfg(test)]
mod tests {
    use super::*;
    use crate::update::refresh;
    #[test]
    fn concurrent() -> Result<()> {
        let t = tempfile::tempdir()?;
        let r = t.path().join("r");
        let db = t.path().join("db");
        std::fs::create_dir(&r)?;
        std::fs::write(r.join("a"), "first")?;
        refresh(&r, &db, 1, &[], false)?;
        let svc = Engine::open(&db, 4)?;
        let cancel = AtomicBool::new(true);
        let ask = |q| svc.search(q, &Options::default(), Duration::from_secs(3), &cancel);
        assert!(ask("first").is_err());
        cancel.store(false, Ordering::Relaxed);
        assert!(
            svc.search("first", &Options::default(), Duration::ZERO, &cancel)
                .is_err()
        );
        std::thread::scope(|s| -> Result<()> {
            for _ in 0..4 {
                s.spawn(|| {
                    for _ in 0..500 {
                        let res = ask("first").unwrap();
                        assert!(matches!((res.generation, res.total), (1, 1) | (2, 0)))
                    }
                });
            }
            std::fs::write(r.join("a"), "second")?;
            refresh(&r, &db, 2, &[], false)?;
            svc.reload()?;
            Ok(())
        })?;
        assert_eq!(ask("second")?.total, 1);
        assert_eq!(ask("first")?.total, 0);
        Ok(())
    }
}
use crate::{
    rank::{Options, Results, run},
    store::Snapshot,
};
use anyhow::{Result, anyhow, ensure};
use std::{
    path::{Path, PathBuf},
    sync::{
        Arc, RwLock,
        atomic::{AtomicBool, AtomicUsize, Ordering},
    },
    time::{Duration, Instant},
};
pub struct Engine {
    dir: PathBuf,
    current: RwLock<Arc<Snapshot>>,
    inflight: AtomicUsize,
    max: usize,
}
struct Permit<'a>(&'a AtomicUsize);
impl Drop for Permit<'_> {
    fn drop(&mut self) {
        self.0.fetch_sub(1, Ordering::Release);
    }
}
impl Engine {
    pub fn open(dir: &Path, max: usize) -> Result<Self> {
        ensure!((1..=64).contains(&max), "invalid concurrency");
        Ok(Self {
            dir: dir.canonicalize()?,
            current: RwLock::new(Arc::new(Snapshot::load(dir)?)),
            inflight: AtomicUsize::new(0),
            max,
        })
    }
    pub fn reload(&self) -> Result<u64> {
        let next = Arc::new(Snapshot::load(&self.dir)?);
        let mut current = self.current.write().map_err(|_| anyhow!("reload lock"))?;
        ensure!(
            next.manifest.root == current.manifest.root,
            "source changed"
        );
        if next.manifest.generation > current.manifest.generation {
            *current = next;
        }
        Ok(current.manifest.generation)
    }
    pub fn search(
        &self,
        q: &str,
        opts: &Options,
        timeout: Duration,
        cancel: &AtomicBool,
    ) -> Result<Results> {
        let start = Instant::now();
        self.inflight
            .fetch_update(Ordering::Acquire, Ordering::Relaxed, |n| {
                (n < self.max).then_some(n + 1)
            })
            .map_err(|_| anyhow!("busy"))?;
        let _permit = Permit(&self.inflight);
        let current = self
            .current
            .read()
            .map_err(|_| anyhow!("snapshot lock"))?
            .clone();
        run(&current, q, opts, &|| {
            ensure!(!cancel.load(Ordering::Relaxed), "cancelled");
            ensure!(start.elapsed() < timeout, "timeout");
            Ok(())
        })
    }
}
