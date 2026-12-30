//! Aura controllers, helpers and renderers are scripts, not LWC modules.
mod api;
mod locker;
mod registry;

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

macro_rules! check {
    ($code:literal,$name:literal,$description:literal) => {
        check!($code, $name, $description, Aura)
    };
    ($code:literal,$name:literal,$description:literal,$category:ident) => {
        Check(
            &Meta {
                code: $code,
                name: $name,
                category: Category::$category,
                severity: Severity::Warning,
                description: $description,
                kinds: &[],
            },
            &[concat!("@salesforce/aura/", $name)],
        )
    };
}

static API: Check = check!(
    "AU001",
    "aura-api",
    "Use supported Aura APIs on the global $A object."
);
static EVENT: Check = check!(
    "AU003",
    "getevt-markup-prefix",
    "Prefix the event name passed to $A.getEvt() with markup://."
);
static ERROR: Check = check!(
    "AU004",
    "no-deprecated-aura-error",
    "Throw an Error instead of calling $A.error()."
);
static COMPONENT: Check = check!(
    "AU005",
    "no-deprecated-component-creation",
    "Avoid deprecated Aura component creation methods."
);
static GET_EVENT: Check = check!(
    "AU006",
    "no-deprecated-event-creation",
    "Use $A.getEvt() with a markup:// event name instead of $A.get()."
);

static INTRINSICS: Check = check!(
    "AU002",
    "ecma-intrinsics",
    "Use ECMAScript members supported by Lightning Locker.",
    Locker
);
static DOCUMENT: Check = check!(
    "AU007",
    "secure-document",
    "Use document members supported by Lightning Locker.",
    Locker
);
static WINDOW: Check = check!(
    "AU008",
    "secure-window",
    "Avoid window APIs blocked by Lightning Locker.",
    Locker
);

const CHECKS: [&Check; 8] = [
    &INTRINSICS,
    &DOCUMENT,
    &WINDOW,
    &API,
    &EVENT,
    &ERROR,
    &COMPONENT,
    &GET_EVENT,
];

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
    api: bool,
    locker: locker::Checks,
    enabled: Vec<&'static Check>,
}

impl Scanner {
    pub(crate) fn new(rules: &[&dyn Rule]) -> Self {
        Self {
            api: rules.iter().any(|r| r.meta().code == API.0.code),
            locker: locker::Checks::new(rules),
            enabled: CHECKS
                .into_iter()
                .filter(|check| rules.iter().any(|r| r.meta().code == check.0.code))
                .collect(),
        }
    }

    pub(crate) fn applies(&self, path: &Path) -> bool {
        !self.enabled.is_empty() && bundle(path).is_some()
    }

    pub(crate) fn scan(&self, path: &str, src: &str) -> Vec<Diagnostic> {
        let arena = Allocator::default();
        let parsed = Parser::new(&arena, src, SourceType::cjs())
            .with_options(ParseOptions {
                preserve_parens: false,
                ..Default::default()
            })
            .parse();
        let mut visitor = Visitor {
            scanner: self,
            hits: Vec::new(),
        };
        if self.api || self.locker.enabled() {
            api::scan(&parsed.program, &mut visitor);
        } else {
            visitor.visit_program(&parsed.program);
        }
        super::javascript::diagnostics(path, src, visitor.hits, &Default::default())
    }
}

struct Visitor<'s> {
    scanner: &'s Scanner,
    hits: Vec<(u32, &'static Meta, String)>,
}

impl Visitor<'_> {
    fn call(&mut self, call: &CallExpression<'_>) {
        if let Some(check) = check_call(call) {
            if self
                .scanner
                .enabled
                .iter()
                .any(|r| r.0.code == check.0.code)
            {
                self.hits
                    .push((call.span.start, check.0, check.0.description.into()));
            }
        }
    }
}

impl<'a> Visit<'a> for Visitor<'_> {
    fn visit_call_expression(&mut self, call: &CallExpression<'a>) {
        self.call(call);
        walk::walk_call_expression(self, call);
    }
}

// The Aura plugin matches identifier spelling, including computed identifiers
// such as $A[error] but excluding quoted property names such as $A['error'].
fn member<'a, 's>(expr: &'s Expression<'a>) -> Option<(&'s Expression<'a>, &'s str)> {
    match expr {
        Expression::StaticMemberExpression(m) => Some((&m.object, m.property.name.as_str())),
        Expression::ComputedMemberExpression(m) => {
            let Expression::Identifier(id) = &m.expression else {
                return None;
            };
            Some((&m.object, id.name.as_str()))
        }
        _ => None,
    }
}

fn check_call(call: &CallExpression<'_>) -> Option<&'static Check> {
    let (receiver, method) = member(&call.callee)?;
    if !receiver.is_specific_id("$A") {
        let (root, service) = member(receiver)?;
        return (root.is_specific_id("$A")
            && service == "componentService"
            && matches!(method, "newComponent" | "newComponentDeprecated"))
        .then_some(&COMPONENT);
    }
    match method {
        "error" => Some(&ERROR),
        "newCmp" | "newCmpAsync" | "newCmpDeprecated" | "newComponentDeprecated" => {
            Some(&COMPONENT)
        }
        "getEvt" | "get" => {
            let Some(Argument::StringLiteral(name)) = call.arguments.first() else {
                return None;
            };
            let value = name.value.as_str();
            match method {
                "getEvt" if !value.starts_with("markup://") => Some(&EVENT),
                "get" if value.starts_with("e.") && value.contains(':') => Some(&GET_EVENT),
                _ => None,
            }
        }
        _ => None,
    }
}
