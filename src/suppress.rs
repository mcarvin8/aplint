//! Suppressing findings, compatible with PMD's mechanisms plus aplint's own:
//!
//! - `@SuppressWarnings('PMD')`, `@SuppressWarnings('PMD.RuleName')` (several
//!   may be comma-separated in one string) on a class, method, constructor or field.
//! - `@SuppressWarnings('aplint')` / `@SuppressWarnings('aplint:AL401')`.
//! - A `// NOPMD` comment on the offending line.
//! - `// aplint-disable-next-line [AL401,EmptyCatchBlock,...]` on the line before.

use crate::rules::{Ctx, Meta, helpers};
use tree_sitter::Node;

const ANNOTATED: &[&str] = &[
    "class_declaration",
    "interface_declaration",
    "enum_declaration",
    "method_declaration",
    "constructor_declaration",
    "field_declaration",
    "local_variable_declaration",
];

/// True if `n` or an enclosing declaration carries a `@SuppressWarnings`
/// annotation that covers `rule`.
pub(crate) fn by_annotation(n: Node, code: &str, name: &str, ctx: &Ctx) -> bool {
    std::iter::once(n)
        .chain(helpers::ancestors(n))
        .filter(|a| ANNOTATED.contains(&a.kind()))
        .filter_map(|a| helpers::annotation(a, "SuppressWarnings", ctx))
        .any(|ann| {
            helpers::any_descendant(ann, false, |s| {
                helpers::string_value(s, ctx)
                    .is_some_and(|v| v.split(',').any(|item| covers(item.trim(), code, name)))
            })
        })
}

fn covers(item: &str, code: &str, name: &str) -> bool {
    let ci = |a: &str, b: &str| a.eq_ignore_ascii_case(b);
    ci(item, "PMD")
        || ci(item, "aplint")
        || item
            .split_once('.')
            .is_some_and(|(p, r)| ci(p, "PMD") && ci(r, name))
        || item
            .split_once(':')
            .is_some_and(|(p, r)| ci(p, "aplint") && (ci(r, code) || ci(r, name)))
}

/// Line-comment suppressions of one file.
pub(crate) struct Comments<'a> {
    lines: Vec<&'a str>,
}

impl<'a> Comments<'a> {
    pub fn new(src: &'a str) -> Self {
        Comments {
            lines: src.lines().collect(),
        }
    }

    /// `line` is 1-based.
    pub fn suppresses(&self, line: usize, rule: &Meta) -> bool {
        self.suppresses_rule(line, rule.code, rule.name)
    }

    pub(crate) fn suppresses_rule(&self, line: usize, code: &str, name: &str) -> bool {
        let comment = |i: usize| {
            self.lines
                .get(i)
                .and_then(|l| l.find("//").map(|p| &l[p..]))
        };
        if comment(line - 1).is_some_and(|c| c.contains("NOPMD")) {
            return true;
        }
        if line < 2 {
            return false;
        }
        let Some(rest) = comment(line - 2)
            .and_then(|c| c.split_once("aplint-disable-next-line"))
            .map(|(_, r)| r)
        else {
            return false;
        };
        let mut targets = rest
            .split(|c: char| c == ',' || c.is_whitespace())
            .filter(|s| !s.is_empty())
            .peekable();
        targets.peek().is_none()
            || targets.any(|t| t.eq_ignore_ascii_case(code) || t.eq_ignore_ascii_case(name))
    }
}
