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
    collections::{BTreeSet, HashSet},
    fs,
    io::Write,
    path::{Path, PathBuf},
};
use tree_sitter::Node;

/// Whether a rule has a safe fix for at least some findings.
pub fn fixable(code: &str) -> bool {
    matches!(code, "AL212" | "AL901")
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
        let mut protected = HashSet::new();
        visit(root, &mut |node| {
            if is_comment(node) {
                protected.extend(node.start_position().row..=node.end_position().row);
            } else if node.kind() == "string_literal" {
                // A suffix after the closing quote is outside the literal.
                protected.extend(node.start_position().row..node.end_position().row);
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
        let updated = apply_edits(src, edits)?;
        validate_syntax(root, &updated)?;
        Some(Self {
            path: path.to_owned(),
            original: src.into(),
            updated,
        })
    }
}

// These two transforms must preserve the entire parse structure.
fn validate_syntax(root: Node<'_>, updated: &str) -> Option<()> {
    let after = parse(updated)?;
    if after.root_node().has_error() || shape(root) != shape(after.root_node()) {
        return None;
    }
    Some(())
}

fn shape(root: Node<'_>) -> Vec<(u16, u32)> {
    let mut nodes = Vec::new();
    visit(root, &mut |n| nodes.push((n.kind_id(), n.child_count())));
    nodes
}

fn apply_edits(src: &str, edits: BTreeSet<Edit>) -> Option<String> {
    if edits.is_empty() {
        return None;
    }
    let mut output = src.to_owned();
    let mut boundary = src.len();
    for edit in edits.into_iter().rev() {
        if edit.end > boundary {
            return None;
        }
        output.replace_range(edit.start..edit.end, edit.replacement);
        boundary = edit.start;
    }
    Some(output)
}

// Reject the whole edit if it introduces a finding, including a baseline miss.
pub(crate) fn improves(before: &[Diagnostic], after: &[Diagnostic]) -> bool {
    let key = |d: &Diagnostic| (d.line, d.column, d.code.clone(), d.message.clone());
    let mut old: Vec<_> = before.iter().map(key).collect();
    let mut new: Vec<_> = after.iter().map(key).collect();
    old.sort_unstable();
    new.sort_unstable();
    let mut remaining = old.iter();
    new.len() < old.len() && new.iter().all(|d| remaining.any(|prior| prior == d))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rejects_invalid_and_structurally_different_replacements() {
        let tree = parse("class X {}").unwrap();
        assert!(validate_syntax(tree.root_node(), "class X {").is_none());
        assert!(validate_syntax(tree.root_node(), "class X { Integer n; }").is_none());
        assert!(validate_syntax(tree.root_node(), "class X { }").is_some());
    }

    #[test]
    fn require_strict_reduction_without_new_diagnostics() {
        let findings =
            crate::Linter::new(crate::rules::all()).lint("X.cls", "@istest class X {}  ");
        assert!(findings.len() >= 2);
        assert!(!improves(&findings, &findings));
        assert!(improves(&findings, &findings[..1]));
        let mut changed = findings[0].clone();
        changed.column += 1;
        assert!(!improves(&findings, &[changed]));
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
