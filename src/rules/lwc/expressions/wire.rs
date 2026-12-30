//! Wire adapter checks using the import binding resolved by Oxc.
use super::{GRAPHQL, Meta, UNKNOWN, USAGE, WIRE, direct_id};
use oxc_ast::{
    AstKind,
    ast::{
        Argument, BindingPatternKind, Decorator, Expression, IdentifierReference, MethodDefinition,
        MethodDefinitionKind, ModuleExportName,
    },
};
use oxc_semantic::{AstNode, Semantic};
use oxc_span::GetSpan;

mod registry;

type Hits = Vec<(u32, &'static Meta, String)>;

pub(super) struct Checks {
    pub usage: bool,
    pub unknown: bool,
    pub graphql: bool,
    pub valid: bool,
}

impl Checks {
    pub fn enabled(&self) -> bool {
        self.usage || self.unknown || self.graphql || self.valid
    }

    pub fn visit(&self, node: &AstNode<'_>, semantic: &Semantic<'_>, hits: &mut Hits) {
        match node.kind() {
            AstKind::Decorator(d) => {
                if self.valid {
                    validate(d, semantic.nodes().parent_kind(node.id()), hits);
                }
                if self.unknown {
                    if let Some(id) = wire_argument(d) {
                        if adapter(id, semantic).is_none() {
                            hits.push((
                                id.span.start,
                                UNKNOWN.0,
                                format!("'{}' is not a known wire adapter.", id.name),
                            ));
                        }
                    }
                }
            }
            AstKind::MethodDefinition(method) if self.graphql && graphql_error(method) => {
                hits.push((method.span.start, GRAPHQL.0, GRAPHQL.0.description.into()));
            }
            AstKind::IdentifierReference(id) if self.usage => {
                if !matches!(adapter(id, semantic), Some(Use::Restricted)) {
                    return;
                }
                // Compare spans so references inside the config object still trigger LW017.
                let wired = semantic.nodes().ancestors(node.id()).any(|ancestor| {
                    matches!(ancestor.kind(), AstKind::Decorator(d)
                        if wire_argument(d).is_some_and(|arg| arg.span == id.span))
                });
                if !wired {
                    hits.push((
                        id.span.start,
                        USAGE.0,
                        format!("Use '{}' only as the first argument to @wire.", id.name),
                    ));
                }
            }
            _ => {}
        }
    }
}

fn wire_argument<'a>(d: &'a Decorator<'a>) -> Option<&'a IdentifierReference<'a>> {
    let Expression::CallExpression(call) = &d.expression else {
        return None;
    };
    if !direct_id(&call.callee, "wire") {
        return None;
    }
    match call.arguments.first()? {
        Argument::Identifier(id) => Some(id),
        _ => None,
    }
}

enum Use {
    Restricted,
    General,
}

fn adapter(id: &IdentifierReference<'_>, semantic: &Semantic<'_>) -> Option<Use> {
    let symbol = semantic
        .scoping()
        .get_reference(id.reference_id.get()?)
        .symbol_id()?;
    let declaration = semantic.symbol_declaration(symbol);
    let export = match declaration.kind() {
        AstKind::ImportSpecifier(spec) => match &spec.imported {
            ModuleExportName::IdentifierName(name) => name.name.as_str(),
            _ => return None,
        },
        AstKind::ImportDefaultSpecifier(_) => "default",
        _ => return None,
    };
    let AstKind::ImportDeclaration(import) = semantic.nodes().parent_kind(declaration.id())? else {
        return None;
    };
    let source = import.source.value.as_str();
    let (namespace, path) = source.split_once('/')?;
    // The Salesforce preset uses lightning/** and @salesforce/**, but only
    // a single *Api path component for commerce and experience.
    if path.split('/').any(|part| part.starts_with('.')) {
        return None;
    }
    match namespace {
        "lightning" if registry::restricted(source, export) => Some(Use::Restricted),
        "lightning" | "@salesforce" => Some(Use::General),
        "commerce" | "experience" if !path.contains('/') && path.ends_with("Api") => {
            match namespace {
                "commerce" if export.ends_with("Adapter") => Some(Use::Restricted),
                "experience" if export.starts_with("get") => Some(Use::Restricted),
                _ => None,
            }
        }
        _ => None,
    }
}

fn validate(d: &Decorator<'_>, parent: Option<AstKind<'_>>, hits: &mut Hits) {
    let start = d.span.start;
    let call = match &d.expression {
        Expression::Identifier(id) if id.name == "wire" => {
            hits.push((start, WIRE.0, "Invoke @wire with an adapter.".into()));
            return;
        }
        Expression::CallExpression(call) if direct_id(&call.callee, "wire") => call,
        _ => return,
    };
    let first = call.arguments.first();
    if !matches!(first, Some(Argument::Identifier(_))) {
        hits.push((
            first.map_or(start, |arg| arg.span().start),
            WIRE.0,
            "Pass an adapter identifier as the first @wire argument.".into(),
        ));
    }
    if let Some(config) = call.arguments.get(1) {
        if !matches!(config, Argument::ObjectExpression(_)) {
            hits.push((
                config.span().start,
                WIRE.0,
                "Pass an object literal as the second @wire argument.".into(),
            ));
        }
    }
    let (is_static, allowed) = match parent {
        Some(AstKind::PropertyDefinition(f)) => (f.r#static, true),
        Some(AstKind::MethodDefinition(m)) => (m.r#static, m.kind == MethodDefinitionKind::Method),
        Some(AstKind::AccessorProperty(a)) => (a.r#static, false),
        _ => (false, false),
    };
    if is_static {
        hits.push((
            start,
            WIRE.0,
            "Remove @wire from this static member.".into(),
        ));
    }
    if !allowed {
        hits.push((start, WIRE.0, "Apply @wire to a field or method.".into()));
    }
}

// The upstream rule looks for a literal graphql argument and checks the
// local binding in the first destructured object parameter.
fn graphql_error(method: &MethodDefinition<'_>) -> bool {
    let graphql = method.decorators.iter().any(|d| matches!(&d.expression, Expression::CallExpression(c)
        if c.arguments.iter().any(|arg| matches!(arg,Argument::Identifier(id) if id.name == "graphql"))));
    if !graphql {
        return false;
    }
    let pattern = method
        .value
        .params
        .items
        .iter()
        .find_map(|p| match &p.pattern.kind {
            BindingPatternKind::ObjectPattern(obj) => Some(obj),
            _ => None,
        });
    pattern.is_some_and(|obj| {
        obj.properties.iter().any(|p| {
            matches!(&p.value.kind,
        BindingPatternKind::BindingIdentifier(id) if id.name == "error")
        })
    })
}
