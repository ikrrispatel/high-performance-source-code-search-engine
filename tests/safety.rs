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

#[test]
fn nested_ignores_and_failed_update_leave_snapshot_intact() -> Result<()> {
    let base = tempfile::tempdir()?;
    let root = base.path().join("r");
    let nested = root.join("child");
    let db = base.path().join("db");
    fs::create_dir_all(&nested)?;
    fs::write(root.join(".gitignore"), "*.log\n")?;
    fs::write(nested.join(".gitignore"), "!keep.log\n")?;
    fs::write(nested.join("keep.log"), "abc")?;
    fs::write(nested.join("skip.log"), "xyz")?;
    assert_eq!(refresh(&root, &db, 2, &[], false)?.files, 1);
    fs::write(nested.join(".gitignore"), [0xff])?;
    assert!(refresh(&root, &db, 2, &[], false).is_err());
    let s = Snapshot::load(&db)?;
    assert_eq!(s.manifest.generation, 1);
    assert!(s.manifest.live.contains_key("child/keep.log"));
    Ok(())
}
