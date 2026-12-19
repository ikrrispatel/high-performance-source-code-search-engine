use anyhow::{Context, Result, bail, ensure};
use regex::{Regex, RegexBuilder};
use regex_syntax::hir::{Hir, HirKind};
pub enum Expr {
    Literal(String, Option<Regex>),
    Pattern(Regex, Vec<u8>),
    Term(String),
    Lang(String),
    Repo(String),
    Path(String),
    Symbol(String),
    And(Box<Expr>, Box<Expr>),
    Or(Box<Expr>, Box<Expr>),
    Not(Box<Expr>),
}
// Only descend into children which every successful match must visit.
fn required(h: &Hir) -> &[u8] {
    match h.kind() {
        HirKind::Literal(l) => &l.0,
        HirKind::Concat(c) => c
            .iter()
            .map(required)
            .max_by_key(|s| s.len())
            .unwrap_or_default(),
        HirKind::Capture(c) => required(&c.sub),
        HirKind::Repetition(r) if r.min > 0 => required(&r.sub),
        _ => &[],
    }
}
fn compile(s: &str, icase: bool) -> Result<Regex> {
    Ok(RegexBuilder::new(s)
        .case_insensitive(icase)
        .nest_limit(32)
        .size_limit(1 << 20)
        .dfa_size_limit(1 << 20)
        .build()?)
}
pub fn parse(q: &str, icase: bool) -> Result<Expr> {
    ensure!(q.len() <= 2048, "query too long");
    let mut tokens = vec![];
    let mut chars = q.char_indices().peekable();
    while let Some((i, c)) = chars.next() {
        if c.is_whitespace() {
            continue;
        }
        ensure!(tokens.len() < 64, "token budget");
        let end = match c {
            '(' | ')' => i + 1,
            '"' | '/' => loop {
                let (j, v) = chars.next().context("unterminated expression")?;
                if v == '\\' {
                    chars.next().context("bad escape")?;
                } else if v == c {
                    break j + 1;
                }
            },
            _ => {
                while chars
                    .peek()
                    .is_some_and(|(_, x)| !x.is_whitespace() && !matches!(x, '(' | ')' | '"'))
                {
                    chars.next();
                }
                chars.peek().map_or(q.len(), |p| p.0)
            }
        };
        tokens.push(&q[i..end])
    }
    tokens.reverse();
    let expr = expression(&mut tokens, icase, 0)?;
    ensure!(
        tokens.is_empty(),
        "unexpected token, use explicit AND or OR"
    );
    Ok(expr)
}
fn expression(ts: &mut Vec<&str>, icase: bool, min: u8) -> Result<Expr> {
    let t = ts.pop().context("expected operand")?;
    let mut left = match t {
        "(" => {
            let x = expression(ts, icase, 0)?;
            ensure!(ts.pop() == Some(")"), "unclosed group");
            x
        }
        "NOT" => Expr::Not(Box::new(expression(ts, icase, 3)?)),
        "AND" | "OR" | ")" => bail!("expected operand"),
        _ if t.starts_with('/') => {
            let p = &t[1..t.len() - 1];
            ensure!(!p.is_empty(), "empty regex");
            let re = compile(p, icase)?;
            let gram = if icase {
                vec![]
            } else {
                required(&regex_syntax::Parser::new().parse(p)?).to_vec()
            };
            Expr::Pattern(re, gram)
        }
        _ if !t.starts_with('"') && t.contains(':') => {
            let (k, v) = t.split_once(':').context("filter")?;
            ensure!(
                !v.is_empty() && (!v.contains(':') || matches!(k, "symbol" | "path")),
                "bad filter"
            );
            match k {
                "term" if crate::index::tokens(v).next() == Some(v) => Expr::Term(v.into()),
                "repo" => Expr::Repo(v.into()),
                "lang" => Expr::Lang(v.into()),
                "symbol" => Expr::Symbol(v.into()),
                "path" => Expr::Path(v.into()),
                _ => bail!("unsupported filter"),
            }
        }
        _ => {
            let s = if t.starts_with('"') {
                serde_json::from_str::<String>(t)?
            } else {
                t.into()
            };
            ensure!(!s.is_empty(), "empty literal");
            let re = if icase {
                Some(compile(&regex::escape(&s), true)?)
            } else {
                None
            };
            Expr::Literal(s, re)
        }
    };
    loop {
        let prec = match ts.last().copied() {
            Some("OR") => 1,
            Some("AND") => 2,
            _ => break,
        };
        if prec < min {
            break;
        }
        ts.pop();
        let rhs = Box::new(expression(ts, icase, prec + 1)?);
        left = if prec == 1 {
            Expr::Or(Box::new(left), rhs)
        } else {
            Expr::And(Box::new(left), rhs)
        };
    }
    Ok(left)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn grammar() -> Result<()> {
        assert!(matches!(parse("a OR b AND NOT c", false)?, Expr::Or(_, _)));
        assert!(matches!(parse("/(abc)?xyz.*/",false)?,Expr::Pattern(_,s) if s==b"xyz"));
        for p in ["/a|abc/", "/a*/", "/(?i)Foo/", "/a{0,5}/"] {
            assert!(matches!(parse(p,false)?,Expr::Pattern(_,s) if s.len()<3));
        }
        for bad in [
            "", "a b", "(a", "NOT", "\"\"", "//", "/[/", "path:", "lang:x:y", "/x/i", "x OR",
            "bad:key",
        ] {
            assert!(parse(bad, false).is_err(), "{bad}")
        }
        Ok(())
    }
}
