//! Shared source locations and suppressions for Lightning JavaScript.
use super::Meta;
use crate::{diagnostic::Diagnostic, suppress::Comments};
use std::collections::BTreeSet;

pub(super) fn diagnostics(
    path: &str,
    src: &str,
    mut hits: Vec<(u32, &'static Meta, String)>,
    disabled: &BTreeSet<(usize, &str)>,
) -> Vec<Diagnostic> {
    // Module policies and expression checks can report out of source order.
    hits.sort_by_key(|hit| hit.0);
    let comments = Comments::new(src);
    let mut out = Vec::new();
    let mut line_start = 0;
    let (mut cursor, mut line, mut column) = (0, 1, 1);
    for (offset, meta, message) in hits {
        let offset = offset as usize;
        for (i, ch) in src[cursor..offset].char_indices() {
            if ch == '\n' {
                line_start = cursor + i + 1;
                line += 1;
                column = 1;
            } else {
                column += 1;
            }
        }
        cursor = offset;
        if !disabled.is_empty()
            && meta
                .aliases()
                .iter()
                .any(|name| disabled.contains(&(line_start, *name)))
        {
            continue;
        }
        if !comments.suppresses(line, meta) {
            out.push(Diagnostic {
                path: path.into(),
                line,
                column,
                code: meta.code.into(),
                rule: meta.name.into(),
                category: meta.category.as_str(),
                severity: meta.severity,
                message,
            });
        }
    }
    out
}
