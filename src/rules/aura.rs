//! Aura controllers, helpers and renderers are scripts, not LWC modules.
use super::{Category, Meta, Rule, Severity};
use crate::diagnostic::Diagnostic;
use oxc_allocator::Allocator;
use oxc_ast::ast::{Argument, CallExpression, Expression};
use oxc_ast_visit::{Visit, walk};
use oxc_parser::{ParseOptions, Parser};
use oxc_span::SourceType;
use std::path::Path;

struct Check(&'static Meta, &'static [&'static str]);
impl Rule for Check {
    fn meta(&self) -> &'static Meta {
        self.0
    }
}

static EVENT: Check = Check(
    &Meta {
        code: "AU003",
        name: "getevt-markup-prefix",
        category: Category::Aura,
        severity: Severity::Warning,
        description: "Prefix the event name passed to $A.getEvt() with markup://.",
        kinds: &[],
    },
    &["@salesforce/aura/getevt-markup-prefix"],
);

const CHECKS: [&Check; 1] = [&EVENT];

pub(super) fn rules() -> impl Iterator<Item = &'static dyn Rule> {
    CHECKS.into_iter().map(|check| check as &dyn Rule)
}

pub(super) fn aliases(code: &str) -> &'static [&'static str] {
    CHECKS
        .into_iter()
        .find(|check| check.0.code == code)
        .map_or(&[], |check| check.1)
}

pub(crate) fn bundle(path: &Path) -> Option<&str> {
    if path.extension()? != "js" {
        return None;
    }
    let dir = path.parent()?;
    if dir.parent()?.file_name()? != "aura" {
        return None;
    }
    let name = dir.file_name()?.to_str()?;
    if matches!(name, "__tests__" | "__mocks__" | "node_modules") {
        return None;
    }
    let suffix = path.file_stem()?.to_str()?.strip_prefix(name)?;
    matches!(suffix, "Controller" | "Helper" | "Renderer").then_some(name)
}

pub(crate) struct Scanner {
    event: bool,
}

impl Scanner {
    pub(crate) fn new(rules: &[&dyn Rule]) -> Self {
        Self {
            event: rules.iter().any(|r| r.meta().code == EVENT.0.code),
        }
    }

    pub(crate) fn applies(&self, path: &Path) -> bool {
        self.event && bundle(path).is_some()
    }

    pub(crate) fn scan(&self, path: &str, src: &str) -> Vec<Diagnostic> {
        let arena = Allocator::default();
        let parsed = Parser::new(&arena, src, SourceType::cjs())
            .with_options(ParseOptions {
                preserve_parens: false,
                ..Default::default()
            })
            .parse();
        let mut visitor = Visitor { hits: Vec::new() };
        visitor.visit_program(&parsed.program);
        super::javascript::diagnostics(path, src, visitor.hits, &Default::default())
    }
}

struct Visitor {
    hits: Vec<(u32, &'static Meta, String)>,
}

impl<'a> Visit<'a> for Visitor {
    fn visit_call_expression(&mut self, call: &CallExpression<'a>) {
        if invalid_event(call) {
            self.hits
                .push((call.span.start, EVENT.0, EVENT.0.description.into()));
        }
        walk::walk_call_expression(self, call);
    }
}

fn invalid_event(call: &CallExpression<'_>) -> bool {
    let Some(Argument::StringLiteral(name)) = call.arguments.first() else {
        return false;
    };
    if name.value.starts_with("markup://") {
        return false;
    }
    // The plugin checks identifier spelling, including a computed identifier.
    match &call.callee {
        Expression::StaticMemberExpression(m) => {
            m.object.is_specific_id("$A") && m.property.name == "getEvt"
        }
        Expression::ComputedMemberExpression(m) => {
            m.object.is_specific_id("$A") && m.expression.is_specific_id("getEvt")
        }
        _ => false,
    }
}
