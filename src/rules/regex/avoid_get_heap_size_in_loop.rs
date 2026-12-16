use super::{Builtin, Scope};
use crate::diagnostic::Severity;
use ::regex::Regex;
use std::sync::LazyLock;

pub(super) static RULE: Builtin = Builtin {
    meta: &super::Meta {
        code: "AL905",
        name: "AvoidGetHeapSizeInLoop",
        category: super::Category::Regex,
        severity: Severity::Error,
        description: "Avoid calling Limits.getHeapSize() in a loop.",
        kinds: &[],
    },
    scope: Scope::Apex,
    check,
};

fn check(_path: &str, src: &str, hits: &mut Vec<usize>) {
    static CALL: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(
            r"(?i)(?:(?:for|while)\s*\([^)]*\)|do)\s*\{[^}]*(?-u:\b)(Limits\.getHeapSize\(\))",
        )
        .unwrap()
    });
    for caps in CALL.captures_iter(src) {
        // The engine locates the captured target by its first literal occurrence.
        hits.push(caps.get(0).unwrap().start() + caps[0].find(&caps[1]).unwrap());
    }
}
