//! Safe, file-local edits shared by preview and write mode.
use crate::{
    Columns,
    diagnostic::Diagnostic,
    parse,
    rules::helpers::{annotation_correction, is_comment},
    visit,
};
use anyhow::{Context, Result, ensure};
use std::{
    collections::{BTreeSet, HashMap, HashSet},
    fs,
    io::Write,
    path::{Path, PathBuf},
};
use tree_sitter::Node;

/// Whether a rule has a safe fix for at least some findings.
pub fn fixable(code: &str) -> bool {
    matches!(
        code,
        "AL203" | "AL204" | "AL205" | "AL206" | "AL212" | "AL901"
    )
}

#[derive(Debug, Eq, Ord, PartialEq, PartialOrd)]
struct Edit {
    start: usize,
    end: usize,
    replacement: &'static str,
}

/// An immutable, validated change to a single file.
#[derive(Debug)]
pub struct FileFix {
    path: PathBuf,
    original: String,
    updated: String,
    // Original one-based locations where a two-character brace edit begins.
    insertions: HashMap<usize, Vec<usize>>,
}

impl FileFix {
    /// Source path as discovered by the workspace.
    pub fn path(&self) -> &Path {
        &self.path
    }

    /// Complete replacement text.
    pub fn updated(&self) -> &str {
        &self.updated
    }

    /// Unified diff without modifying the source file.
    pub fn diff(&self) -> String {
        let name = self
            .path
            .to_string_lossy()
            .replace(std::path::MAIN_SEPARATOR, "/");
        let name = name.trim_start_matches("./");
        similar::TextDiff::from_lines(&self.original, &self.updated)
            .unified_diff()
            .header(&format!("a/{name}"), &format!("b/{name}"))
            .to_string()
    }

    /// Atomically replace this file if its contents still match the scanned source.
    pub fn apply(&self) -> Result<()> {
        let path = &self.path;
        let mut tmp =
            tempfile::NamedTempFile::new_in(path.parent().context("missing parent directory")?)?;
        tmp.write_all(self.updated.as_bytes())?;
        let meta = path.symlink_metadata()?;
        ensure!(
            meta.is_file() && !meta.permissions().readonly(),
            "refusing to replace {}",
            path.display()
        );
        tmp.as_file().set_permissions(meta.permissions())?;
        ensure!(
            fs::read(path)? == self.original.as_bytes(),
            "{} changed since scanning",
            path.display()
        );
        tmp.persist(path)
            .with_context(|| format!("cannot replace {}", path.display()))?;
        Ok(())
    }

    pub(crate) fn plan(path: &Path, src: &str, diags: &[Diagnostic]) -> Option<Self> {
        let targets: HashSet<_> = diags
            .iter()
            .filter(|d| fixable(&d.code))
            .map(|d| (d.code.as_ref(), d.line, d.column))
            .collect();
        if targets.is_empty() || path.is_symlink() {
            return None;
        }
        let tree = parse(src)?;
        let root = tree.root_node();
        if root.has_error() {
            return None;
        }
        let mut edits = BTreeSet::new();
        let columns = Columns::new(src);
        let mut bodies = Vec::new();
        let mut protected = HashSet::new();
        visit(root, &mut |node| {
            if is_comment(node) {
                protected.extend(node.start_position().row..=node.end_position().row);
            } else if node.kind() == "string_literal" {
                // A suffix after the closing quote is outside the literal.
                protected.extend(node.start_position().row..node.end_position().row);
            }
            let mut wrap = |field: &str, codes: &[&str]| {
                let Some(body) = node.child_by_field_name(field) else {
                    return;
                };
                let pos = body.start_position();
                if codes
                    .iter()
                    .any(|code| targets.contains(&(*code, pos.row + 1, columns.get(pos) + 1)))
                    && eligible_body(body)
                {
                    bodies.push(body);
                }
            };
            match node.kind() {
                "if_statement" => {
                    // AL203 and AL204 point to the same consequence. Plan it just once.
                    wrap("consequence", &["AL203", "AL204"]);
                    wrap("alternative", &["AL204"]);
                }
                "for_statement" | "enhanced_for_statement" => wrap("body", &["AL205"]),
                "while_statement" => wrap("body", &["AL206"]),
                _ => {}
            }
            if node.kind() == "annotation" {
                let pos = node.start_position();
                if targets.contains(&("AL212", pos.row + 1, columns.get(pos) + 1))
                    && let Some(name) = node.child_by_field_name("name")
                    && let Some(replacement) = annotation_correction(&src[name.byte_range()])
                {
                    edits.insert(Edit {
                        start: name.start_byte(),
                        end: name.end_byte(),
                        replacement,
                    });
                }
            }
        });
        let mut start = 0;
        for (row, line) in src.split_inclusive('\n').enumerate() {
            let body = line.strip_suffix('\n').unwrap_or(line);
            let body = body.strip_suffix('\r').unwrap_or(body);
            let trimmed = body.trim_end_matches([' ', '\t']);
            if !trimmed.is_empty()
                && !protected.contains(&row)
                && targets.contains(&("AL901", row + 1, trimmed.chars().count() + 1))
            {
                edits.insert(Edit {
                    start: start + trimmed.len(),
                    end: start + body.len(),
                    replacement: "",
                });
            }
            start += line.len();
        }
        let mut insertions = HashMap::<usize, Vec<usize>>::new();
        let mut changes: Vec<_> = edits.into_iter().collect();
        for body in &bodies {
            // Nested statements can end at the same byte. Each needs its own closing brace.
            for (offset, pos, replacement) in [
                (body.start_byte(), body.start_position(), "{ "),
                (body.end_byte(), body.end_position(), " }"),
            ] {
                changes.push(Edit {
                    start: offset,
                    end: offset,
                    replacement,
                });
                insertions
                    .entry(pos.row + 1)
                    .or_default()
                    .push(columns.get(pos) + 1);
            }
        }
        changes.sort_unstable();
        let updated = apply_edits(src, changes)?;
        validate_syntax(root, &updated, &bodies)?;
        Some(Self {
            path: path.to_owned(),
            original: src.into(),
            updated,
            insertions,
        })
    }
}

// Declarations can change scope. Only accept known statement forms with a clear boundary.
fn eligible_body(body: Node<'_>) -> bool {
    matches!(
        body.kind(),
        "expression_statement"
            | "return_statement"
            | "throw_statement"
            | "break_statement"
            | "continue_statement"
            | "if_statement"
            | "for_statement"
            | "enhanced_for_statement"
            | "while_statement"
    ) && !body.prev_sibling().is_some_and(is_comment)
}

// Compare each original node to its counterpart. Only a planned statement may
// gain a single enclosing block. This also checks which if owns each else.
fn validate_syntax(root: Node<'_>, updated: &str, bodies: &[Node<'_>]) -> Option<()> {
    let after = parse(updated)?;
    if after.root_node().has_error() {
        return None;
    }
    let wrapped: HashSet<_> = bodies.iter().map(Node::id).collect();
    let mut stack = vec![(root, after.root_node())];
    while let Some((old, mut new)) = stack.pop() {
        if wrapped.contains(&old.id()) {
            if new.kind() != "block" || new.child_count() != 3 {
                return None;
            }
            new = new.child(1)?;
        }
        if old.kind_id() != new.kind_id() || old.child_count() != new.child_count() {
            return None;
        }
        let mut a = old.walk();
        let mut b = new.walk();
        stack.extend(old.children(&mut a).zip(new.children(&mut b)));
    }
    Some(())
}

fn apply_edits(
    src: &str,
    edits: impl IntoIterator<Item = Edit, IntoIter: DoubleEndedIterator + ExactSizeIterator>,
) -> Option<String> {
    let edits = edits.into_iter();
    if edits.len() == 0 {
        return None;
    }
    let mut output = src.to_owned();
    let mut boundary = src.len();
    for edit in edits.rev() {
        if edit.end > boundary {
            return None;
        }
        output.replace_range(edit.start..edit.end, edit.replacement);
        boundary = edit.start;
    }
    Some(output)
}

// Reject the whole edit if it introduces a finding, including a baseline miss.
impl FileFix {
    pub(crate) fn improves(&self, before: &[Diagnostic], after: &[Diagnostic]) -> bool {
        let key = |d: &Diagnostic| (d.line, d.column, d.code.clone(), d.message.clone());
        let mut old: Vec<_> = before
            .iter()
            .map(|d| {
                let mut item = key(d);
                if let Some(columns) = self.insertions.get(&d.line) {
                    item.1 += 2 * columns.iter().filter(|&&col| col <= d.column).count();
                }
                item
            })
            .collect();
        let mut new: Vec<_> = after.iter().map(key).collect();
        old.sort_unstable();
        new.sort_unstable();
        let mut remaining = old.iter();
        new.len() < old.len() && new.iter().all(|d| remaining.any(|prior| prior == d))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rejects_invalid_and_structurally_different_replacements() {
        let tree = parse("class X {}").unwrap();
        assert!(validate_syntax(tree.root_node(), "class X {", &[]).is_none());
        assert!(validate_syntax(tree.root_node(), "class X { Integer n; }", &[]).is_none());
        assert!(validate_syntax(tree.root_node(), "class X { }", &[]).is_some());
    }

    #[test]
    fn rejects_different_statement_kinds_with_equal_child_counts() {
        let tree = parse("class X { void f() { while (a) break; } }").unwrap();
        let updated = "class X { void f() { while (a) continue; } }";
        assert!(validate_syntax(tree.root_node(), updated, &[]).is_none());
    }

    #[test]
    fn only_allows_wrapping_the_original_statement() {
        let tree = parse("class X { void f() { if (a) run(); } }").unwrap();
        let root = tree.root_node();
        let mut bodies = Vec::new();
        visit(root, &mut |node| {
            if node.kind() == "expression_statement" {
                bodies.push(node);
            }
        });
        let valid = |body| {
            let updated = format!("class X {{ void f() {{ if (a) {body} }} }}");
            validate_syntax(root, &updated, &bodies).is_some()
        };
        assert!(valid("{ run(); }"));
        assert!(!valid("{ run(); other(); }"));
        assert!(!valid("{ return; }"));
        assert!(!valid("run();"));
    }

    #[test]
    fn require_strict_reduction_without_new_diagnostics() {
        let findings =
            crate::Linter::new(crate::rules::all()).lint("X.cls", "@istest class X {}  ");
        let plan = FileFix::plan(Path::new("X.cls"), "@istest class X {}  ", &findings).unwrap();
        assert!(findings.len() >= 2);
        assert!(!plan.improves(&findings, &findings));
        assert!(plan.improves(&findings, &findings[..1]));
        let mut changed = findings[0].clone();
        changed.column += 1;
        assert!(!plan.improves(&findings, &[changed]));
    }

    #[test]
    fn duplicate_adjacent_and_conflicting_edits() {
        let edit = |start, end| Edit {
            start,
            end,
            replacement: "x",
        };
        assert_eq!(
            apply_edits("abcd", BTreeSet::from([edit(0, 1), edit(0, 1), edit(1, 4)])).unwrap(),
            "xx"
        );
        assert!(apply_edits("abcd", BTreeSet::from([edit(0, 2), edit(1, 3)])).is_none());
    }
}
