//! Safe, file-local edits shared by preview and write mode.
use crate::{
    Columns,
    diagnostic::Diagnostic,
    parse,
    rules::helpers::{annotation_correction, any_descendant, is_comment},
    rules::options::{IndentStyle, NoMixedIndentation},
    visit,
};
use anyhow::{Context, Result, ensure};
use std::{
    collections::{BTreeMap, BTreeSet, HashMap, HashSet},
    fs,
    io::Write,
    path::{Path, PathBuf},
};
use tree_sitter::Node;

/// Whether a rule has a safe fix for at least some findings.
pub fn fixable(code: &str) -> bool {
    matches!(
        code,
        "AL103"
            | "AL108"
            | "AL203"
            | "AL204"
            | "AL205"
            | "AL206"
            | "AL207"
            | "AL212"
            | "AL901"
            | "AL902"
    )
}

#[derive(Debug, Eq, Ord, PartialEq, PartialOrd)]
struct Edit {
    start: usize,
    end: usize,
    replacement: String,
}

/// An immutable, validated change to a single file.
#[derive(Debug)]
pub struct FileFix {
    path: PathBuf,
    original: String,
    updated: String,
    positions: Positions,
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

    pub(crate) fn plan(
        path: &Path,
        src: &str,
        diags: &[Diagnostic],
        policy: Option<NoMixedIndentation>,
    ) -> Option<Self> {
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
        let mut expected = HashMap::new();
        let mut removals = HashSet::new();
        let mut locals = Vec::new();
        let mut protected = HashSet::new();
        visit(root, &mut |node| {
            // Leading whitespace on the closing line can still be literal content.
            if is_comment(node)
                || (node.kind() == "string_literal"
                    && node.start_position().row != node.end_position().row)
            {
                protected.extend(node.start_position().row..=node.end_position().row);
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
                "method_declaration" => {
                    if let Some(name) = node.child_by_field_name("name") {
                        let pos = name.start_position();
                        if targets.contains(&("AL103", pos.row + 1, columns.get(pos) + 1))
                            && let Some((mods, replacement)) = test_modifiers(node, src)
                        {
                            expected.insert(mods.id(), vec![replacement.clone()]);
                            edits.insert(Edit {
                                start: mods.start_byte(),
                                end: mods.end_byte(),
                                replacement,
                            });
                        }
                    }
                }
                "local_variable_declaration" => {
                    let pos = node.start_position();
                    let mut cursor = node.walk();
                    let mut vars = node.children_by_field_name("declarator", &mut cursor);
                    let unused = vars.any(|var| {
                        var.child_by_field_name("value").is_none()
                            && var.child_by_field_name("name").is_some_and(|name| {
                                let at = name.start_position();
                                targets.contains(&("AL108", at.row + 1, columns.get(at) + 1))
                            })
                    });
                    if unused {
                        // Do not let AL207 split a combined declaration into new
                        // deletion candidates on the next pass.
                        if removable_local(node, src) {
                            removals.insert(pos.row);
                            expected.insert(node.id(), Vec::new());
                        }
                    } else if targets.contains(&("AL207", pos.row + 1, columns.get(pos) + 1)) {
                        locals.push(node);
                    }
                }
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
                        replacement: replacement.into(),
                    });
                }
            }
        });
        let mut indents = HashMap::new();
        let mut offset = 0;
        for (index, line) in src.split_inclusive('\n').enumerate() {
            let start = offset;
            offset += line.len();
            if protected.contains(&index) {
                continue;
            }
            let row = index + 1;
            let body = line.strip_suffix('\n').unwrap_or(line);
            let body = body.strip_suffix('\r').unwrap_or(body);
            let trimmed = body.trim_end_matches([' ', '\t']);
            // Whole-line edits take precedence over indentation and trimming.
            if removals.contains(&index) || targets.contains(&("AL901", row, 1)) {
                edits.insert(Edit {
                    start,
                    end: offset,
                    replacement: String::new(),
                });
                continue;
            }
            if trimmed.is_empty() {
                continue;
            }
            if trimmed.len() != body.len()
                && targets.contains(&("AL901", row, trimmed.chars().count() + 1))
            {
                edits.insert(Edit {
                    start: start + trimmed.len(),
                    end: start + body.len(),
                    replacement: String::new(),
                });
            }
            if let Some(policy) = policy
                && targets.contains(&("AL902", row, 1))
            {
                let prefix = &body[..body.len() - body.trim_start_matches([' ', '\t']).len()];
                if let Some(replacement) = normalize_indent(prefix, policy) {
                    indents.insert(index, replacement.clone());
                    edits.insert(Edit {
                        start,
                        end: start + prefix.len(),
                        replacement,
                    });
                }
            }
        }
        // AL207 must reuse the corrected prefix on every new line.
        for node in locals {
            let indent = indents.get(&node.start_position().row).map(String::as_str);
            if let Some((parts, separators)) = split_local(node, src, indent) {
                expected.insert(node.id(), parts);
                edits.extend(separators);
            }
        }
        let mut changes: Vec<_> = edits.into_iter().collect();
        for body in &bodies {
            // Nested statements can end at the same byte. Each needs its own closing brace.
            for (offset, replacement) in [(body.start_byte(), "{ "), (body.end_byte(), " }")] {
                changes.push(Edit {
                    start: offset,
                    end: offset,
                    replacement: replacement.into(),
                });
            }
        }
        changes.sort_unstable();
        let positions = Positions::new(src, &changes)?;
        let updated = apply_edits(src, changes)?;
        validate_changes(root, &updated, &bodies, &expected)?;
        Some(Self {
            path: path.to_owned(),
            original: src.into(),
            updated,
            positions,
        })
    }
}

// Tabs advance to the next tab stop, including after a partial run of spaces.
fn normalize_indent(prefix: &str, policy: NoMixedIndentation) -> Option<String> {
    let width = usize::from(policy.tab_width.get());
    let columns = prefix.bytes().fold(0, |col, ch| match ch {
        b'\t' => col + (width - col % width),
        _ => col + 1,
    });
    match policy.indent_style {
        IndentStyle::Spaces => Some(" ".repeat(columns)),
        IndentStyle::Tabs if columns % width == 0 => Some("\t".repeat(columns / width)),
        IndentStyle::Tabs => None,
    }
}

// Only rewrite plain static, parameterless test methods. Annotations and
// comments in the modifier list need a decision about ordering or ownership.
fn test_modifiers<'a>(node: Node<'a>, src: &str) -> Option<(Node<'a>, String)> {
    let mods = node.named_child(0)?;
    let ty = node.child_by_field_name("type")?;
    if ty.kind() != "void_type"
        || node.child_by_field_name("parameters")?.named_child_count() != 0
        || node.child_by_field_name("body").is_none()
        || !src[mods.end_byte()..ty.start_byte()].trim().is_empty()
    {
        return None;
    }
    let mut words = vec!["@IsTest"];
    let mut seen = HashSet::new();
    for word in src[mods.byte_range()].split_ascii_whitespace() {
        let key = match word.to_ascii_lowercase().as_str() {
            "static" => "static",
            "public" | "private" => "visibility",
            "testmethod" => "test",
            _ => return None,
        };
        if !seen.insert(key) {
            return None;
        }
        if key != "test" {
            words.push(word);
        }
    }
    (seen.contains("static") && seen.contains("test")).then(|| (mods, words.join(" ")))
}

// Share the line, scope, modifier and comment checks with AL207.
fn standalone_local<'a>(node: Node<'_>, src: &'a str) -> Option<(&'a str, &'a str, &'a str)> {
    if node.parent()?.kind() != "block" || node.start_position().row != node.end_position().row {
        return None;
    }
    let ty = node.child_by_field_name("type")?;
    let prefix = &src[..node.start_byte()];
    let indent = prefix.rsplit('\n').next()?;
    let tail = src[node.end_byte()..].split('\n').next()?;
    if ty.start_byte() != node.start_byte() || !indent.trim().is_empty() || !tail.trim().is_empty()
    {
        return None;
    }
    let mut comment = false;
    visit(node, &mut |n| comment |= is_comment(n));
    if comment {
        return None;
    }
    let eol = if tail.ends_with('\r') { "\r\n" } else { "\n" };
    Some((indent, eol, &src[ty.byte_range()]))
}

fn removable_local(node: Node<'_>, src: &str) -> bool {
    if standalone_local(node, src).is_none() {
        return false;
    }
    let mut cursor = node.walk();
    if node
        .children_by_field_name("declarator", &mut cursor)
        .count()
        != 1
    {
        return false;
    }
    // A preceding comment or next-line directive could attach to a different statement.
    if node.prev_named_sibling().is_some_and(is_comment) {
        return false;
    }
    // Dynamic queries can bind names assembled outside the current block.
    !any_descendant(
        node.parent().expect("standalone local has a block"),
        true,
        |n| {
            n.kind() == "method_invocation"
                && n.child_by_field_name("name").is_some_and(|name| {
                    matches!(
                        src[name.byte_range()].to_ascii_lowercase().as_str(),
                        "query" | "countquery" | "getquerylocator" | "search"
                    )
                })
        },
    )
}

// Replace only the separators. Keep every declarator, including its initializer,
// byte-for-byte and validate the resulting sibling declarations after parsing.
fn split_local(
    node: Node<'_>,
    src: &str,
    corrected: Option<&str>,
) -> Option<(Vec<String>, Vec<Edit>)> {
    let (indent, eol, ty_text) = standalone_local(node, src)?;
    let indent = corrected.unwrap_or(indent);
    let mut cursor = node.walk();
    let mut vars = node.children_by_field_name("declarator", &mut cursor);
    let first = vars.next()?;
    let mut parts = vec![src[node.start_byte()..first.end_byte()].to_owned()];
    let mut end = first.end_byte();
    let mut edits = Vec::new();
    for var in vars {
        edits.push(Edit {
            start: end,
            end: var.start_byte(),
            replacement: format!(";{eol}{indent}{ty_text} "),
        });
        parts.last_mut()?.push(';');
        parts.push(format!("{ty_text} {}", &src[var.byte_range()]));
        end = var.end_byte();
    }
    parts.last_mut()?.push_str(&src[end..node.end_byte()]);
    Some((parts, edits))
}

type Location = (usize, usize);

// Map each edit's original end to the start of the unchanged text following it.
#[derive(Debug)]
struct Positions(BTreeMap<Location, Location>);

impl Positions {
    fn new(src: &str, edits: &[Edit]) -> Option<Self> {
        fn advance((line, col): Location, text: &str) -> Location {
            match text.rsplit_once('\n') {
                Some((before, last)) => (
                    line + before.matches('\n').count() + 1,
                    last.chars().count() + 1,
                ),
                None => (line, col + text.chars().count()),
            }
        }
        let mut map = BTreeMap::new();
        let mut old = (1, 1);
        let mut new = old;
        let mut end = 0;
        for edit in edits {
            let gap = src.get(end..edit.start)?;
            old = advance(advance(old, gap), &src[edit.start..edit.end]);
            new = advance(advance(new, gap), &edit.replacement);
            map.insert(old, new);
            end = edit.end;
        }
        Some(Self(map))
    }

    fn translate(&self, pos: Location) -> Location {
        let Some((&old, &new)) = self.0.range(..=pos).next_back() else {
            return pos;
        };
        if pos.0 == old.0 {
            (new.0, new.1 + (pos.1 - old.1))
        } else {
            (new.0 + (pos.0 - old.0), pos.1)
        }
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
#[cfg(test)]
fn validate_syntax(root: Node<'_>, updated: &str, bodies: &[Node<'_>]) -> Option<()> {
    validate_changes(root, updated, bodies, &HashMap::new())
}

fn validate_changes(
    root: Node<'_>,
    updated: &str,
    bodies: &[Node<'_>],
    expected: &HashMap<usize, Vec<String>>,
) -> Option<()> {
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
        if old.kind_id() != new.kind_id() {
            return None;
        }
        let mut a = old.walk();
        let mut b = new.walk();
        let mut children = new.children(&mut b);
        for child in old.children(&mut a) {
            if let Some(parts) = expected.get(&child.id()) {
                for part in parts {
                    let actual = children.next()?;
                    if actual.kind_id() != child.kind_id() || &updated[actual.byte_range()] != part
                    {
                        return None;
                    }
                }
            } else {
                stack.push((child, children.next()?));
            }
        }
        if children.next().is_some() {
            return None;
        }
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
        output.replace_range(edit.start..edit.end, &edit.replacement);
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
                (item.0, item.1) = self.positions.translate((d.line, d.column));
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
    fn map_unicode_columns_and_lines_after_replacements() {
        let src = "a\n\nxy\u{1f680}, z\nend";
        let start = src.find(',').unwrap();
        let positions = Positions::new(
            src,
            &[Edit {
                start,
                end: start + 2,
                replacement: ";\n  Integer ".into(),
            }],
        )
        .unwrap();
        assert_eq!(positions.translate((3, 5)), (3, 5));
        assert_eq!(positions.translate((3, 6)), (4, 11));
        assert_eq!(positions.translate((3, 8)), (4, 13));
        assert_eq!(positions.translate((5, 3)), (6, 3));
    }

    #[test]
    fn split_only_unmodified_locals_on_their_own_line() {
        for (line, eligible) in [
            ("  Integer a, b;  ", true),
            ("  final Integer a, b;", false),
            ("  run(); Integer a, b;", false),
            ("  Integer a, b; run();", false),
        ] {
            let src = format!("class X {{ void f() {{\n{line}\n}} }}");
            let tree = parse(&src).unwrap();
            assert!(!tree.root_node().has_error(), "{line}");
            let mut local = None;
            visit(tree.root_node(), &mut |node| {
                if node.kind() == "local_variable_declaration" {
                    local = Some(node);
                }
            });
            assert_eq!(
                split_local(local.unwrap(), &src, None).is_some(),
                eligible,
                "{line}"
            );
        }
    }

    #[test]
    fn reject_conflicting_or_missing_test_modifiers() {
        for signature in [
            "static void f() {}",
            "static testMethod void f();",
            "private public static testMethod void f() {}",
            "static testMethod testMethod void f() {}",
        ] {
            let src = format!("class X {{ {signature} }}");
            let tree = parse(&src).unwrap();
            let mut checked = false;
            visit(tree.root_node(), &mut |node| {
                if node.kind() == "method_declaration" {
                    assert!(test_modifiers(node, &src).is_none(), "{signature}");
                    checked = true;
                }
            });
            assert!(checked);
        }
    }

    #[test]
    fn reject_unexpected_replacement_text_or_kind() {
        let tree = parse("class X { Integer x; }").unwrap();
        let root = tree.root_node();
        let mut expected = HashMap::new();
        visit(root, &mut |node| {
            if node.kind() == "field_declaration" {
                expected.insert(node.id(), vec!["Integer y;".to_owned()]);
            }
        });
        assert!(validate_changes(root, "class X { Integer x; }", &[], &expected).is_none());
        assert!(validate_changes(root, "class X { Integer y; }", &[], &expected).is_some());
        for parts in expected.values_mut() {
            parts[0] = "void f() {}".into();
        }
        assert!(validate_changes(root, "class X { void f() {} }", &[], &expected).is_none());
    }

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
        let plan =
            FileFix::plan(Path::new("X.cls"), "@istest class X {}  ", &findings, None).unwrap();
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
            replacement: "x".into(),
        };
        assert_eq!(
            apply_edits("abcd", BTreeSet::from([edit(0, 1), edit(0, 1), edit(1, 4)])).unwrap(),
            "xx"
        );
        assert!(apply_edits("abcd", BTreeSet::from([edit(0, 2), edit(1, 3)])).is_none());
    }
}
