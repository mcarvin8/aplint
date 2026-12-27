//! Built-in Salesforce Code Analyzer Regex checks and workspace text rules.
use super::{Category, Meta, Rule};
use crate::{diagnostic::Diagnostic, suppress::Comments};
use std::borrow::Cow;

mod avoid_get_heap_size_in_loop;
mod avoid_old_salesforce_api_versions;
mod avoid_terms_with_implicit_bias;
mod min_version_for_abstract_virtual_classes_with_private_method;
mod no_mixed_indentation;
mod no_trailing_whitespace;

enum Scope {
    Apex,
    Xml,
    Text,
}

struct Builtin {
    meta: &'static Meta,
    scope: Scope,
    check: fn(&str, &str, &mut Vec<usize>),
}

impl Rule for Builtin {
    fn meta(&self) -> &'static Meta {
        self.meta
    }
}

static BUILTINS: [&Builtin; 6] = [
    &no_trailing_whitespace::RULE,
    &no_mixed_indentation::RULE,
    &avoid_terms_with_implicit_bias::RULE,
    &avoid_old_salesforce_api_versions::RULE,
    &avoid_get_heap_size_in_loop::RULE,
    &min_version_for_abstract_virtual_classes_with_private_method::RULE,
];

pub(super) fn rules() -> impl Iterator<Item = &'static dyn Rule> {
    BUILTINS.into_iter().map(|r| r as &dyn Rule)
}

impl Builtin {
    fn applies(&self, path: &std::path::Path) -> bool {
        match self.scope {
            Scope::Apex => crate::is_apex_path(path),
            Scope::Xml => path
                .extension()
                .is_some_and(|e| e.eq_ignore_ascii_case("xml")),
            Scope::Text => true,
        }
    }
}

pub(crate) struct Scanner(Vec<&'static Builtin>);

impl Scanner {
    pub(crate) fn new(selected: &[&dyn Rule]) -> Self {
        Self(
            BUILTINS
                .into_iter()
                .filter(|b| selected.iter().any(|r| r.meta().code == b.meta.code))
                .collect(),
        )
    }

    pub(crate) fn applies(&self, path: &std::path::Path) -> bool {
        self.0.iter().any(|r| r.applies(path))
    }

    pub(crate) fn scan(
        &self,
        path: &str,
        src: &str,
        custom: Option<&crate::config::Config>,
        out: &mut Vec<Diagnostic>,
    ) {
        let file = std::path::Path::new(path);
        let mut comments = None;
        let mut hits = Vec::new();
        let before = out.len();
        enum Source<'a> {
            Builtin(&'static Meta),
            Custom(&'a crate::config::CustomRule),
        }
        let mut emit = |offsets: &mut Vec<usize>, source: Source<'_>| {
            let (code, name, severity, message) = match source {
                Source::Builtin(m) => (m.code, m.name, m.severity, m.description),
                Source::Custom(r) => (
                    r.name.as_str(),
                    r.name.as_str(),
                    r.severity,
                    r.message.as_str(),
                ),
            };
            // Each check emits ascending byte offsets. Advance once through the text.
            let (mut cursor, mut line, mut column) = (0, 1, 1);
            for offset in offsets.drain(..) {
                for c in src[cursor..offset].chars() {
                    if c == '\n' {
                        line += 1;
                        column = 1;
                    } else {
                        column += 1;
                    }
                }
                cursor = offset;
                if crate::is_apex_path(file)
                    && comments
                        .get_or_insert_with(|| Comments::new(src))
                        .suppresses_rule(line, code, name)
                {
                    continue;
                }
                let (code, rule) = match source {
                    Source::Builtin(m) => (Cow::Borrowed(m.code), Cow::Borrowed(m.name)),
                    Source::Custom(r) => (Cow::Owned(r.name.clone()), Cow::Owned(r.name.clone())),
                };
                out.push(Diagnostic {
                    path: path.into(),
                    line,
                    column,
                    code,
                    rule,
                    category: Category::Regex.as_str(),
                    severity,
                    message: message.into(),
                });
            }
        };
        for builtin in self.0.iter().filter(|b| b.applies(file)) {
            (builtin.check)(path, src, &mut hits);
            emit(&mut hits, Source::Builtin(builtin.meta));
        }
        if let Some(config) = custom {
            for (rule, pattern) in config.matching_regex(file) {
                hits.extend(pattern.find_iter(src).map(|m| m.start()));
                emit(&mut hits, Source::Custom(rule));
            }
        }
        if out.len() != before {
            out.sort_by(|a, b| (a.line, a.column, &a.code).cmp(&(b.line, b.column, &b.code)));
        }
    }
}
