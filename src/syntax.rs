use anyhow::{Context, Result, ensure};
use serde::{Deserialize, Serialize};
use tree_sitter::{Node, Parser};
#[derive(Serialize, Deserialize, PartialEq, Debug)]
pub struct Symbol {
    pub name: String,
    pub kind: String,
    pub start: usize,
    pub end: usize,
    pub line: usize,
    pub doc: Option<String>,
}
pub fn extract(lang: &str, text: &str) -> Result<Vec<Symbol>> {
    let grammar = match lang {
        "rust" => tree_sitter_rust::LANGUAGE,
        "go" => tree_sitter_go::LANGUAGE,
        "java" => tree_sitter_java::LANGUAGE,
        "python" => tree_sitter_python::LANGUAGE,
        _ => return Ok(vec![]),
    };
    let mut parser = Parser::new();
    parser.set_language(&grammar.into())?;
    let mut callbacks = 0usize;
    let mut progress = |_: &tree_sitter::ParseState| {
        callbacks += 1;
        if callbacks > 500_000 {
            std::ops::ControlFlow::Break(())
        } else {
            std::ops::ControlFlow::Continue(())
        }
    };
    let options = tree_sitter::ParseOptions::new().progress_callback(&mut progress);
    let tree = parser
        .parse_with_options(
            &mut |offset, _| text.as_bytes().get(offset..).unwrap_or_default(),
            None,
            Some(options),
        )
        .context("parse failed or exceeded progress budget")?;
    let mut c = tree.walk();
    let mut out = Vec::new();
    loop {
        let n = c.node();
        if let Some((kind, name)) = classify(n, lang) {
            let name = text[name.byte_range()].trim_matches(['"', '`']);
            if !name.is_empty() && name.len() <= 512 {
                ensure!(out.len() < 20000, "too many symbols");
                let doc = n
                    .prev_named_sibling()
                    .filter(|v| {
                        v.kind().contains("comment")
                            && v.end_position().row + 1 >= n.start_position().row
                    })
                    .map(|s| text[s.byte_range()].trim().chars().take(256).collect());
                out.push(Symbol {
                    name: name.into(),
                    kind: kind.into(),
                    start: n.start_byte(),
                    end: n.end_byte(),
                    line: n.start_position().row + 1,
                    doc,
                });
            }
        }
        if c.goto_first_child() {
            continue;
        }
        while !c.goto_next_sibling() {
            if !c.goto_parent() {
                return Ok(out);
            }
        }
    }
}
fn classify<'a>(n: Node<'a>, lang: &str) -> Option<(&'static str, Node<'a>)> {
    let kind = match n.kind() {
        "function_item" | "function_definition" | "function_declaration" => {
            let in_body = n.parent().and_then(|p| p.parent()).is_some_and(|p| {
                matches!(p.kind(), "class_definition" | "impl_item" | "trait_item")
            });
            if in_body { "method" } else { "function" }
        }
        "class_definition" | "class_declaration" => "class",
        "struct_item" => "struct",
        "enum_item" => "enum",
        "interface_declaration" | "trait_item" => "interface",
        "method_declaration" | "function_signature_item" => "method",
        "type_spec" => match n.child_by_field_name("type")?.kind() {
            "interface_type" => "interface",
            "struct_type" => "struct",
            _ => "type",
        },
        "use_declaration" => return Some(("import", n.child_by_field_name("argument")?)),
        "import_spec" => return Some(("import", n.child_by_field_name("path")?)),
        "import_declaration" | "import_statement" | "import_from_statement" if lang != "go" => {
            return Some(("import", n.named_child(0)?));
        }
        _ => return None,
    };
    Some((kind, n.child_by_field_name("name")?))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn labeled() -> Result<()> {
        for (lang, code, labels) in [
            (
                "rust",
                "/// demo\nstruct Row; fn find(){} use std::io;",
                vec![
                    ("struct", "Row"),
                    ("function", "find"),
                    ("import", "std::io"),
                ],
            ),
            (
                "go",
                "package p\nimport \"fmt\"\ntype X interface{}\nfunc (x S) Get() {}\n",
                vec![("import", "fmt"), ("interface", "X"), ("method", "Get")],
            ),
            (
                "java",
                "import a.B; class Box { void run() {} } interface I {}",
                vec![
                    ("import", "a.B"),
                    ("class", "Box"),
                    ("method", "run"),
                    ("interface", "I"),
                ],
            ),
            (
                "python",
                "import os\nclass C:\n def ask(self): pass\ndef read(): pass",
                vec![
                    ("import", "os"),
                    ("class", "C"),
                    ("method", "ask"),
                    ("function", "read"),
                ],
            ),
        ] {
            let syms = extract(lang, code)?;
            assert_eq!(
                syms.iter()
                    .map(|s| (s.kind.as_str(), s.name.as_str()))
                    .collect::<Vec<_>>(),
                labels
            );
            for s in &syms {
                assert!(code[s.start..s.end].contains(&s.name));
            }
            if lang == "rust" {
                assert_eq!(syms[0].doc.as_deref(), Some("/// demo"))
            }
        }
        extract("rust", "fn incomplete(")?;
        Ok(())
    }
}
