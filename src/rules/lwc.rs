//! Native checks on static imports in Lightning Web Component modules.
use super::{Category, Meta, Rule, Severity};
use crate::{diagnostic::Diagnostic, suppress::Comments};
use oxc_allocator::Allocator;
use oxc_ast::ast::Statement;
use oxc_parser::Parser;
use oxc_span::SourceType;
use std::path::Path;

struct ImportRule {
    meta: &'static Meta,
    aliases: &'static [&'static str],
    matches: fn(&str) -> bool,
}

impl Rule for ImportRule {
    fn meta(&self) -> &'static Meta {
        self.meta
    }
}

macro_rules! import_rule {
    ($code:literal,$name:literal,$description:literal,$matches:expr) => {
        ImportRule {
            meta: &Meta {
                code: $code,
                name: $name,
                category: Category::Lwc,
                severity: Severity::Warning,
                description: $description,
                kinds: &[],
            },
            aliases: &[concat!("@lwc/lwc-platform/", $name)],
            matches: $matches,
        }
    };
}

static CATALOG: [ImportRule; 4] = [
    import_rule!(
        "LP002",
        "no-aura-libs",
        "Avoid importing Aura libraries in Lightning Web Components.",
        |s| {
            let word = |v: &str| {
                !v.is_empty() && v.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_')
            };
            s.split_once(':')
                .is_some_and(|(ns, name)| word(ns) && word(name))
        }
    ),
    // Upstream checks prefixes, including names without a slash after the prefix.
    import_rule!(
        "LP003",
        "no-community-import",
        "Community imports restrict this component to Experience Builder sites.",
        |s| s.starts_with("@salesforce/community")
    ),
    import_rule!(
        "LP030",
        "no-site-import",
        "Site imports restrict this component to Experience Builder sites.",
        |s| s.starts_with("@salesforce/site")
    ),
    import_rule!(
        "LP031",
        "no-wire-service",
        "Avoid importing the legacy wire-service module.",
        |s| s == "wire-service"
    ),
];

pub(super) fn rules() -> impl Iterator<Item = &'static dyn Rule> {
    CATALOG.iter().map(|r| r as &dyn Rule)
}

pub(super) fn aliases(code: &str) -> &'static [&'static str] {
    CATALOG
        .iter()
        .find(|r| r.meta.code == code)
        .map_or(&[], |r| r.aliases)
}

/// Only JavaScript modules directly inside lwc/<bundle>/ are in scope.
pub(crate) fn bundle(path: &Path) -> Option<&str> {
    if path.extension()? != "js" {
        return None;
    }
    let dir = path.parent()?;
    if dir.parent()?.file_name()? != "lwc" {
        return None;
    }
    let name = dir.file_name()?.to_str()?;
    (!matches!(name, "__tests__" | "__mocks__" | "node_modules")).then_some(name)
}

pub(crate) struct Scanner(Vec<&'static ImportRule>);
impl Scanner {
    pub(crate) fn new(rules: &[&dyn Rule]) -> Self {
        Self(
            CATALOG
                .iter()
                .filter(|entry| rules.iter().any(|r| r.meta().code == entry.meta.code))
                .collect(),
        )
    }

    pub(crate) fn applies(&self, path: &Path) -> bool {
        !self.0.is_empty() && bundle(path).is_some()
    }

    pub(crate) fn scan(&self, path: &str, src: &str) -> Vec<Diagnostic> {
        let arena = Allocator::default();
        let parsed = Parser::new(&arena, src, SourceType::mjs()).parse();
        let comments = Comments::new(src);
        let mut out = Vec::new();
        let (mut cursor, mut line, mut column) = (0, 1, 1);
        for statement in &parsed.program.body {
            let Statement::ImportDeclaration(import) = statement else {
                continue;
            };
            let source = import.source.value.as_str();
            let offset = import.span.start as usize;
            for ch in src[cursor..offset].chars() {
                if ch == '\n' {
                    line += 1;
                    column = 1;
                } else {
                    column += 1;
                }
            }
            cursor = offset;
            for rule in &self.0 {
                let meta = rule.meta;
                if (rule.matches)(source) && !comments.suppresses(line, meta) {
                    out.push(Diagnostic {
                        path: path.into(),
                        line,
                        column,
                        code: meta.code.into(),
                        rule: meta.name.into(),
                        category: meta.category.as_str(),
                        severity: meta.severity,
                        message: format!("{} ({source})", meta.description),
                    });
                }
            }
        }
        out
    }
}
