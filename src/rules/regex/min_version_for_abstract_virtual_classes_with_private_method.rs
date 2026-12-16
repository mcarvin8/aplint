use super::{Builtin, Scope};
use crate::diagnostic::Severity;
use ::regex::Regex;
use std::sync::LazyLock;

pub(super) static RULE: Builtin = Builtin {
    meta: &super::Meta {
        code: "AL906",
        name: "MinVersionForAbstractVirtualClassesWithPrivateMethod",
        category: super::Category::Regex,
        severity: Severity::Error,
        description: "Use API version 61.0 or later for abstract or virtual classes with private methods.",
        kinds: &[],
    },
    scope: Scope::Apex,
    check,
};

fn check(path: &str, src: &str, hits: &mut Vec<usize>) {
    static METHOD: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(
            r"(?is)(?:^|\s)(?:virtual|abstract)[^{]*\s+class\s+.*\n\s*(private [^{]+\([^)]*\)\s*\{)",
        ).unwrap()
    });
    static OLD: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(r"(?i)<apiVersion>\s*(?:[1-9]|[1-5][0-9]|60)(?:\.[0-9])?\s*</apiVersion>")
            .unwrap()
    });
    if let Some(caps) = METHOD.captures(src) {
        if std::fs::read_to_string(format!("{path}-meta.xml")).is_ok_and(|xml| OLD.is_match(&xml)) {
            hits.push(caps.get(0).unwrap().start() + caps[0].find(&caps[1]).unwrap());
        }
    }
}
