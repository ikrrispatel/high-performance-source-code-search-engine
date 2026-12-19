use anyhow::{Result, ensure};
use cap_std::{ambient_authority, fs::Dir};
use ignore::gitignore::{Gitignore, GitignoreBuilder};
use serde::{Deserialize, Serialize};
use std::{io::Read, path::Path};
pub const MAX_FILE: usize = 512 * 1024;
pub const MAX_BYTES: usize = 256 * 1024 * 1024;
#[derive(Serialize, Deserialize, Debug, PartialEq)]
pub struct Source {
    pub path: String,
    pub id: String,
    pub hash: String,
    pub lang: String,
    pub text: String,
}
impl Source {
    pub fn new(path: String, text: String) -> Self {
        let lang = match path.rsplit('.').next().unwrap_or("") {
            "rs" => "rust",
            "go" => "go",
            "py" => "python",
            "java" => "java",
            "ts" | "tsx" => "typescript",
            "cc" | "cpp" | "hpp" | "h" => "cpp",
            "js" => "javascript",
            "c" => "c",
            _ => "text",
        };
        Self {
            id: digest(path.as_bytes()),
            hash: digest(text.as_bytes()),
            path,
            text,
            lang: lang.into(),
        }
    }
}
pub fn digest(b: &[u8]) -> String {
    blake3::hash(b).to_hex().to_string()
}
#[derive(Default)]
pub struct Inventory {
    pub files: Vec<Source>,
    pub skipped: usize,
    pub bytes: usize,
    visited: usize,
    ignore_bytes: usize,
    ignore_lines: usize,
}
fn read(dir: &Dir, name: &str) -> Result<Option<String>> {
    let mut bytes = Vec::new();
    dir.open(name)?
        .take(MAX_FILE as u64 + 1)
        .read_to_end(&mut bytes)?;
    Ok(if bytes.len() > MAX_FILE || bytes.contains(&0) {
        None
    } else {
        String::from_utf8(bytes).ok()
    })
}
pub fn scan(root: &Path, exclude: &[String]) -> Result<Inventory> {
    ensure!(!root.symlink_metadata()?.is_symlink(), "symlink root");
    let mut rules = GitignoreBuilder::new("");
    ensure!(
        exclude.len() <= 1024 && exclude.iter().map(String::len).sum::<usize>() <= 65536,
        "exclusion budget"
    );
    for pat in exclude {
        rules.add_line(None, pat)?;
    }
    let mut inv = Inventory::default();
    inv.walk(
        &Dir::open_ambient_dir(root, ambient_authority())?,
        Path::new(""),
        &mut vec![],
        &rules.build()?,
    )?;
    inv.files.sort_unstable_by(|a, b| a.path.cmp(&b.path));
    Ok(inv)
}
impl Inventory {
    fn walk(
        &mut self,
        dir: &Dir,
        base: &Path,
        stack: &mut Vec<Gitignore>,
        exclude: &Gitignore,
    ) -> Result<()> {
        ensure!(stack.len() < 64, "directory depth");
        let mut rules = GitignoreBuilder::new(base);
        match dir.symlink_metadata(".gitignore") {
            Ok(md) => {
                ensure!(md.is_file(), "invalid ignore file");
                let data = read(dir, ".gitignore")?
                    .ok_or_else(|| anyhow::anyhow!("invalid ignore data"))?;
                self.ignore_bytes += data.len();
                self.ignore_lines += data.lines().count();
                ensure!(
                    self.ignore_bytes <= 1 << 20 && self.ignore_lines <= 8192,
                    "ignore budget"
                );
                for line in data.lines() {
                    rules.add_line(None, line)?;
                }
            }
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
            Err(e) => return Err(e.into()),
        }
        stack.push(rules.build()?);
        for entry in dir.entries()? {
            let e = entry?;
            self.visited += 1;
            ensure!(self.visited <= 200_000, "entry budget");
            let name = e.file_name();
            let Some(name) = name.to_str() else {
                self.skipped += 1;
                continue;
            };
            let path = base.join(name);
            let ty = e.file_type()?;
            let ignored = stack
                .iter()
                .rev()
                .map(|r| r.matched(&path, ty.is_dir()))
                .find(|m| !m.is_none())
                .is_some_and(|m| m.is_ignore());
            if name.starts_with('.')
                || ignored
                || exclude.matched(&path, ty.is_dir()).is_ignore()
                || ty.is_symlink()
            {
                self.skipped += 1;
                continue;
            }
            if ty.is_dir() {
                self.walk(&dir.open_dir(name)?, &path, stack, exclude)?;
            } else if ty.is_file()
                && e.metadata()?.len() <= MAX_FILE as u64
                && let Some(text) = read(dir, name)?
            {
                self.bytes += text.len();
                ensure!(
                    self.bytes <= MAX_BYTES && self.files.len() < 50_000,
                    "source budget"
                );
                self.files
                    .push(Source::new(path.to_string_lossy().into_owned(), text));
            } else {
                self.skipped += 1
            }
        }
        stack.pop();
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn inputs() -> Result<()> {
        use std::os::unix::fs::symlink;
        let t = tempfile::tempdir()?;
        let r = t.path();
        for (n, data) in [
            (".gitignore", "*.tmp\n".as_bytes()),
            ("ok.rs", b"hi"),
            ("zero", b""),
            ("bad", b"\xff"),
            ("bin", b"\0"),
            ("x.tmp", b"x"),
            ("exclude", b"x"),
        ] {
            std::fs::write(r.join(n), data)?;
        }
        std::fs::write(r.join("big"), vec![0; MAX_FILE + 1])?;
        symlink("/etc", r.join("outside"))?;
        let a = scan(r, &["exclude".into()])?;
        assert_eq!(a.files.len(), 2);
        assert_eq!(a.files[0].path, "ok.rs");
        std::fs::write(r.join("ok.rs"), "new")?;
        let b = scan(r, &["exclude".into()])?;
        assert_eq!(a.files[0].id, b.files[0].id);
        assert_ne!(a.files[0].hash, b.files[0].hash);
        Ok(())
    }
}
