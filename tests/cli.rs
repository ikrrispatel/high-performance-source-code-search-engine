use std::process::Command;
#[test]
fn cli_smoke() {
    let t = tempfile::tempdir().unwrap();
    let r = t.path().join("root");
    std::fs::create_dir(&r).unwrap();
    std::fs::write(r.join("a.rs"), "fn example() {}").unwrap();
    let call = |args: &[&str]| {
        Command::new(env!("CARGO_BIN_EXE_siftline"))
            .current_dir(t.path())
            .args(["--index", "data"])
            .args(args)
            .output()
            .unwrap()
    };
    for args in [
        &["index", "root"][..],
        &["update", "root"],
        &["stats"],
        &["verify"],
        &["search", "example"],
        &["symbol", "example"],
        &["bench", "example"],
        &["compact"],
    ] {
        let out = call(args);
        assert!(out.status.success(), "{:?}", out.stderr);
        let json: serde_json::Value = serde_json::from_slice(&out.stdout).unwrap();
        if args.contains(&"example") && args[0] != "bench" {
            assert_eq!(json["total"], 1)
        }
    }
    assert!(!call(&["search", "/[/"]).status.success());
}
