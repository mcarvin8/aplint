//! Built-in text rules from Salesforce Code Analyzer's Regex engine.
use super::{Category, Meta, Rule};
use crate::{diagnostic::Diagnostic, suppress::Comments};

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

    pub(crate) fn scan(&self, path: &str, src: &str, out: &mut Vec<Diagnostic>) {
        let file = std::path::Path::new(path);
        let mut comments = None;
        let mut hits = Vec::new();
        let before = out.len();
        for builtin in self.0.iter().filter(|b| b.applies(file)) {
            let meta = builtin.meta;
            (builtin.check)(path, src, &mut hits);
            // Each check emits ascending byte offsets. Advance once through the text.
            let (mut cursor, mut line, mut column) = (0, 1, 1);
            for offset in hits.drain(..) {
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
                        .suppresses(line, meta)
                {
                    continue;
                }
                out.push(Diagnostic {
                    path: path.into(),
                    line,
                    column,
                    code: meta.code,
                    rule: meta.name,
                    category: meta.category.as_str(),
                    severity: meta.severity,
                    message: meta.description.into(),
                });
            }
        }
        if out.len() > before {
            out.sort_by_key(|d| (d.line, d.column, d.code));
        }
    }
}
