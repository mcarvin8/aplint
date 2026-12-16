use super::{Builtin, Scope};
use crate::diagnostic::Severity;
use ::regex::Regex;
use std::sync::LazyLock;

pub(super) static RULE: Builtin = Builtin {
    meta: &super::Meta {
        code: "AL902",
        name: "NoMixedIndentation",
        category: super::Category::Regex,
        severity: Severity::Warning,
        description: "Use either tabs or spaces for indentation.",
        kinds: &[],
    },
    scope: Scope::Apex,
    check,
};

fn check(_path: &str, src: &str, hits: &mut Vec<usize>) {
    if src.contains('\t') {
        static MIXED: LazyLock<Regex> =
            LazyLock::new(|| Regex::new(r"(?m)^(?: +\t|\t+ )").unwrap());
        hits.extend(MIXED.find_iter(src).map(|m| m.start()));
    }
}
