use super::{Builtin, Scope};
use crate::diagnostic::Severity;

pub(super) static RULE: Builtin = Builtin {
    meta: &super::Meta {
        code: "AL901",
        name: "NoTrailingWhitespace",
        category: super::Category::Regex,
        severity: Severity::Info,
        description: "Remove trailing whitespace or the extra blank line.",
        kinds: &[],
    },
    scope: Scope::Apex,
    check,
};

fn check(_path: &str, src: &str, hits: &mut Vec<usize>) {
    let mut previous_blank = false;
    let mut start = 0;
    for (i, line) in src.split_inclusive('\n').enumerate() {
        let body = line.strip_suffix('\n').unwrap_or(line);
        let body = body.strip_suffix('\r').unwrap_or(body);
        let trimmed = body.trim_end_matches([' ', '\t']);
        if trimmed.is_empty() {
            // The lookbehind in Code Analyzer requires two preceding line breaks.
            if i >= 2 && previous_blank && line.ends_with('\n') {
                hits.push(start);
            }
        } else if trimmed.len() < body.len() && !trimmed.trim().is_empty() {
            hits.push(start + trimmed.len());
        }
        previous_blank = trimmed.is_empty();
        start += line.len();
    }
}
