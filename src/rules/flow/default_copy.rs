use crate::flow::{FlowCtx, children, name, named_elements};
use crate::rules::prelude::*;

pub struct DefaultCopy;

/// True if `s` starts with `<word><sep><digits><sep>of<sep><letter>`, the
/// name Flow Builder gives a pasted copy (`Copy_1_of_X`, label `Copy 1 of X`).
fn is_copy(s: &str, sep: char) -> bool {
    let Some(rest) = s.strip_prefix("Copy").and_then(|r| r.strip_prefix(sep)) else {
        return false;
    };
    let digits = rest.len() - rest.trim_start_matches(|c: char| c.is_ascii_digit()).len();
    if digits == 0 {
        return false;
    }
    rest[digits..]
        .strip_prefix(sep)
        .and_then(|r| r.strip_prefix("of"))
        .and_then(|r| r.strip_prefix(sep))
        .is_some_and(|r| r.starts_with(|c: char| c.is_ascii_alphabetic()))
}

impl Rule for DefaultCopy {
    fn meta(&self) -> &'static Meta {
        &Meta {
            code: "AL703",
            name: "DefaultCopy",
            category: Category::Flow,
            severity: Severity::Warning,
            description: "Copied elements should be renamed from Flow Builder's default 'Copy_N_of_' name and label.",
            kinds: &[],
        }
    }

    fn check_flow(&self, ctx: &mut FlowCtx) {
        let flow = ctx.flow;
        for el in named_elements(flow) {
            let Some(n) = name(el) else { continue };
            if is_copy(n, '_') {
                ctx.report(el, format!("'{n}' has a default copy name"));
            } else if children(el, "label").any(|l| l.text().is_some_and(|t| is_copy(t, ' '))) {
                ctx.report(el, format!("'{n}' has a default copy label"));
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::is_copy;

    #[test]
    fn copies() {
        assert!(is_copy("Copy_1_of_Update", '_'));
        assert!(is_copy("Copy_12_of_x2", '_'));
        assert!(is_copy("Copy 3 of Get Records", ' '));
        assert!(!is_copy("Copy__of_X", '_'));
        assert!(!is_copy("Copy_1_of_2", '_'));
        assert!(!is_copy("Copy_1_of_", '_'));
        assert!(!is_copy("Copy 1 of X", '_'));
        assert!(!is_copy("MyCopy_1_of_X", '_'));
        assert!(!is_copy("Copy_1_Of_X", '_'));
    }
}
