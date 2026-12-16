use super::{Builtin, Scope};
use crate::diagnostic::Severity;
use ::regex::Regex;
use std::sync::LazyLock;

pub(super) static RULE: Builtin = Builtin {
    meta: &super::Meta {
        code: "AL903",
        name: "AvoidTermsWithImplicitBias",
        category: super::Category::Regex,
        severity: Severity::Info,
        description: "Replace a term that can carry implicit bias.",
        kinds: &[],
    },
    scope: Scope::Text,
    check,
};

fn check(_path: &str, src: &str, hits: &mut Vec<usize>) {
    // JavaScript uses ASCII word boundaries even for Unicode source.
    static TERMS: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(
            r"(?i)(?-u:\b)(?:(?:black|white)\s*list[0-9a-z_]*|(?:black|brown)\s*out[0-9a-z_]*|slaves?(?-u:\b))",
        ).unwrap()
    });
    hits.extend(TERMS.find_iter(src).map(|m| m.start()));
}
