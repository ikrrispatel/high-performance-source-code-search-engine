use anyhow::Result;
use siftline::{
    query::parse,
    store::Snapshot,
    update::{compact, refresh},
};
use std::fs;
#[test]
fn policy_and_reverts() -> Result<()> {
    let t = tempfile::tempdir()?;
    let r = t.path().join("src");
    let db = t.path().join("db");
    fs::create_dir(&r)?;
    fs::write(r.join("excluded"), "inert")?;
    fs::write(r.join("code"), "a")?;
    refresh(&r, &db, 1, &["excluded".into()], true)?;
    for x in ["b", "a", "b", "a"] {
        fs::write(r.join("code"), x)?;
        refresh(&r, &db, 1, &[], false)?;
        let s = Snapshot::load(&db)?;
        s.verify()?;
        assert_eq!(s.manifest.live.len(), 1);
        assert_eq!(s.segments.len(), 1);
        assert_eq!(s.segments[0].docs[0].src.text, x);
    }
    compact(&db, 1)?;
    assert_eq!(refresh(&r, &db, 1, &[], false)?.files, 1);
    assert!(refresh(&r, &db, 1, &["other".into()], false).is_err());
    assert_eq!(fs::read_to_string(db.join(".gitignore"))?.trim(), "*");
    Ok(())
}
#[test]
fn filter_values() {
    assert!(parse("symbol:std::io", false).is_ok());
    assert!(parse("term:a-b", false).is_err());
    assert!(parse(&format!("term:{}", "a".repeat(129)), false).is_err());
}
#[test]
fn ignore_limits() -> Result<()> {
    let root = tempfile::tempdir()?;
    fs::write(root.path().join(".gitignore"), "x\n".repeat(9000))?;
    assert!(siftline::scan::scan(root.path(), &[]).is_err());
    Ok(())
}
