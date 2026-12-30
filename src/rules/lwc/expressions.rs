//! Expression checks shared by the LWC and LWC platform plugins.
use super::{Category, Meta, Rule, Severity};
use oxc_ast::{
    AstKind,
    ast::{Expression, MemberExpression, Program},
};
use oxc_semantic::SemanticBuilder;
use oxc_span::GetSpan;

mod apex;
mod browser;
mod decorators;
mod lifecycle;
mod wire;

struct Check(&'static Meta, &'static [&'static str]);

impl Rule for Check {
    fn meta(&self) -> &'static Meta {
        self.0
    }
}

macro_rules! check {
    ($code:literal, $prefix:literal, $name:literal, $level:ident, $msg:literal) => {
        Check(
            &Meta {
                code: $code,
                name: $name,
                severity: Severity::$level,
                category: Category::Lwc,
                description: $msg,
                kinds: &[],
            },
            &[concat!($prefix, $name)],
        )
    };
}

static AURA: Check = check!(
    "LP001",
    "@lwc/lwc-platform/",
    "no-aura",
    Warning,
    "Avoid the $A identifier in Lightning Web Components."
);
static PROCESS: Check = check!(
    "LP028",
    "@lwc/lwc-platform/",
    "no-process-env",
    Warning,
    "Avoid using process in Lightning Web Components."
);
static REASSIGN: Check = check!(
    "LW003",
    "@lwc/lwc/",
    "no-api-reassignments",
    Warning,
    "Avoid reassigning public @api properties."
);
static DEPRECATED: Check = check!(
    "LW007",
    "@lwc/lwc/",
    "no-deprecated",
    Warning,
    "Avoid deprecated Lightning component APIs."
);
static ATTRIBUTES: Check = check!(
    "LW006",
    "@lwc/lwc/",
    "no-attributes-during-construction",
    Warning,
    "Avoid setting reflected attributes in the constructor."
);
static ASYNC: Check = check!(
    "LW005",
    "@lwc/lwc/",
    "no-async-operation",
    Warning,
    "Avoid setTimeout, setInterval and requestAnimationFrame in Lightning Web Components."
);
static CHILDREN: Check = check!(
    "LW016",
    "@lwc/lwc/",
    "no-template-children",
    Warning,
    "Avoid direct access to the children of this.template."
);
static EVENT: Check = check!(
    "LW019",
    "@lwc/lwc/",
    "prefer-custom-event",
    Warning,
    "Use CustomEvent instead of Event to dispatch events."
);
static QUERY: Check = check!(
    "LW009",
    "@lwc/lwc/",
    "no-document-query",
    Warning,
    "Avoid document-level DOM queries in Lightning Web Components."
);
static HTML: Check = check!(
    "LW012",
    "@lwc/lwc/",
    "no-inner-html",
    Error,
    "Avoid innerHTML, outerHTML and insertAdjacentHTML in Lightning Web Components."
);

static UPPER: Check = check!(
    "LW013",
    "@lwc/lwc/",
    "no-leading-uppercase-api-name",
    Warning,
    "Start public property names with a lowercase letter."
);
static API: Check = check!(
    "LW028",
    "@lwc/lwc/",
    "valid-api",
    Warning,
    "Validate public properties and @api decorators."
);
static TRACK: Check = check!(
    "LW030",
    "@lwc/lwc/",
    "valid-track",
    Warning,
    "Only apply @track to instance fields without decorator arguments."
);

static USAGE: Check = check!(
    "LW017",
    "@lwc/lwc/",
    "no-unexpected-wire-adapter-usages",
    Warning,
    "Use restricted wire adapters only as the first argument to @wire."
);
static UNKNOWN: Check = check!(
    "LW018",
    "@lwc/lwc/",
    "no-unknown-wire-adapters",
    Warning,
    "Use an imported adapter recognized by the Salesforce wire adapter configuration."
);
static GRAPHQL: Check = check!(
    "LW029",
    "@lwc/lwc/",
    "valid-graphql-wire-adapter-callback-parameters",
    Warning,
    "Use errors instead of error in a GraphQL wire callback."
);
static WIRE: Check = check!(
    "LW031",
    "@lwc/lwc/",
    "valid-wire",
    Warning,
    "Validate @wire arguments and decorator targets."
);

static APEX: Check = check!(
    "LT004",
    "@salesforce/lightning/",
    "valid-apex-method-invocation",
    Warning,
    "Pass an Apex method no arguments or a single object containing named parameters."
);

const CHECKS: [&Check; 18] = [
    &DEPRECATED,
    &REASSIGN,
    &ATTRIBUTES,
    &ASYNC,
    &CHILDREN,
    &EVENT,
    &AURA,
    &PROCESS,
    &QUERY,
    &HTML,
    &UPPER,
    &API,
    &TRACK,
    &USAGE,
    &UNKNOWN,
    &GRAPHQL,
    &WIRE,
    &APEX,
];

pub(super) fn rules() -> impl Iterator<Item = &'static dyn Rule> {
    CHECKS.into_iter().map(|r| r as &dyn Rule)
}

pub(super) fn aliases(code: &str) -> &'static [&'static str] {
    CHECKS
        .into_iter()
        .find(|r| r.0.code == code)
        .map_or(&[], |r| r.1)
}

pub(super) struct Checks {
    deprecated: bool,
    attributes: bool,
    timers: bool,
    children: bool,
    event: bool,
    apex: bool,
    aura: bool,
    process: bool,
    query: bool,
    html: bool,
    decorators: decorators::Checks,
    wire: wire::Checks,
}

impl Checks {
    pub(super) fn new(rules: &[&dyn Rule]) -> Self {
        let selected = |check: &Check| rules.iter().any(|r| r.meta().code == check.0.code);
        Self {
            deprecated: selected(&DEPRECATED),
            attributes: selected(&ATTRIBUTES),
            timers: selected(&ASYNC),
            children: selected(&CHILDREN),
            event: selected(&EVENT),
            apex: selected(&APEX),
            aura: selected(&AURA),
            process: selected(&PROCESS),
            query: selected(&QUERY),
            html: selected(&HTML),
            wire: wire::Checks {
                usage: selected(&USAGE),
                unknown: selected(&UNKNOWN),
                graphql: selected(&GRAPHQL),
                valid: selected(&WIRE),
            },
            decorators: decorators::Checks {
                reassign: selected(&REASSIGN),
                upper: selected(&UPPER),
                api: selected(&API),
                track: selected(&TRACK),
            },
        }
    }

    pub(super) fn enabled(&self) -> bool {
        self.deprecated
            || self.attributes
            || self.timers
            || self.children
            || self.event
            || self.apex
            || self.aura
            || self.process
            || self.query
            || self.html
            || self.decorators.enabled()
            || self.wire.enabled()
    }

    pub(super) fn scan(&self, program: &Program<'_>, hits: &mut Vec<(u32, &'static Meta, String)>) {
        let semantic = SemanticBuilder::new()
            .with_build_jsdoc(false)
            .build(program)
            .semantic;
        let nodes = semantic.nodes();
        let base = (self.attributes || self.deprecated)
            .then(|| lifecycle::base_class(program))
            .flatten();
        let mut public = std::collections::HashSet::new();
        for node in nodes.iter() {
            let kind = node.kind();
            self.wire.visit(node, &semantic, hits);
            if let AstKind::Class(class) = kind {
                if self.decorators.enabled() {
                    self.decorators.scan(class, hits, &mut public);
                }
                if let Some(name) = base {
                    if class
                        .super_class
                        .as_ref()
                        .is_some_and(|s| direct_id(s, name))
                    {
                        if self.attributes {
                            lifecycle::constructor(class, hits);
                        }
                        if self.deprecated && class.is_declaration() {
                            lifecycle::deprecated(class, hits);
                        }
                    }
                }
                continue;
            }
            if let AstKind::AssignmentExpression(expr) = kind {
                if !public.is_empty() {
                    if let Some(name) = lifecycle::reassigned(expr, node, &semantic, &public) {
                        hits.push((
                            expr.span.start,
                            REASSIGN.0,
                            format!("Avoid reassigning the public property '{name}'."),
                        ));
                    }
                }
            }
            if self.children {
                if let Some(pos) = browser::template_child(kind) {
                    hits.push((pos, CHILDREN.0, CHILDREN.0.description.into()));
                }
            }
            let parent = nodes.parent_kind(node.id());
            let check = match kind {
                AstKind::CallExpression(call)
                    if self.timers && browser::timer(&call.callee, &semantic) =>
                {
                    &ASYNC
                }
                AstKind::NewExpression(new)
                    if self.event && browser::global(&new.callee, "Event", &semantic) =>
                {
                    &EVENT
                }
                AstKind::CallExpression(call) if self.query && is_query(&call.callee) => &QUERY,
                AstKind::CallExpression(call) if self.apex => {
                    if let Some(message) = apex::invalid_invocation(call, &semantic) {
                        hits.push((call.span.start, APEX.0, message.into()));
                    }
                    continue;
                }
                _ if self.aura && identifier(kind) == Some("$A") => &AURA,
                _ if self.html && is_html(kind, parent) => &HTML,
                // Match the plugin's current-scope exception for process.
                _ if self.process
                    && is_process(kind, parent, || {
                        let parent = nodes.parent_node(node.id())?;
                        nodes.parent_kind(parent.id())
                    })
                    && semantic
                        .scoping()
                        .get_binding(node.scope_id(), "process")
                        .is_none() =>
                {
                    &PROCESS
                }
                _ => continue,
            };
            hits.push((kind.span().start, check.0, check.0.description.into()));
        }
    }
}

fn identifier(kind: AstKind<'_>) -> Option<&str> {
    match kind {
        AstKind::IdentifierName(id) => Some(id.name.as_str()),
        AstKind::IdentifierReference(id) => Some(id.name.as_str()),
        AstKind::BindingIdentifier(id) => Some(id.name.as_str()),
        AstKind::LabelIdentifier(id) => Some(id.name.as_str()),
        _ => None,
    }
}

fn is_html(kind: AstKind<'_>, parent: Option<AstKind<'_>>) -> bool {
    if !matches!(
        parent,
        Some(AstKind::StaticMemberExpression(_) | AstKind::ComputedMemberExpression(_))
    ) {
        return false;
    }
    let name = match kind {
        AstKind::StringLiteral(s) => Some(s.value.as_str()),
        _ => identifier(kind),
    };
    matches!(name, Some("innerHTML" | "outerHTML" | "insertAdjacentHTML"))
}

// ESLint uses property.name, which also accepts computed identifiers but not strings.
fn property<'a>(member: &'a MemberExpression<'_>) -> Option<&'a str> {
    match member {
        MemberExpression::StaticMemberExpression(m) => Some(m.property.name.as_str()),
        MemberExpression::ComputedMemberExpression(m) => match &m.expression {
            Expression::Identifier(id) => Some(id.name.as_str()),
            _ => None,
        },
        _ => None,
    }
}

// The Lightning plugins match direct ESTree identifiers. Oxc's is_specific_id
// and get_member_expr also unwrap TypeScript assertions and non-null expressions.
fn direct_id(expr: &Expression<'_>, name: &str) -> bool {
    matches!(expr, Expression::Identifier(id) if id.name == name)
}

fn is_query(callee: &Expression<'_>) -> bool {
    let Some(member) = callee.as_member_expression() else {
        return false;
    };
    let receiver = member.object();
    (direct_id(receiver, "document")
        || receiver.as_member_expression().and_then(property) == Some("document"))
        && matches!(
            property(member),
            Some(
                "querySelector"
                    | "querySelectorAll"
                    | "getElementsByClassName"
                    | "getElementsByName"
                    | "getElementsByTagName"
                    | "getElementsByTagNameNS"
                    | "getElementById"
            )
        )
}

fn is_process<'a>(
    kind: AstKind<'a>,
    parent: Option<AstKind<'a>>,
    grandparent: impl FnOnce() -> Option<AstKind<'a>>,
) -> bool {
    let (object, process_property) = match kind {
        AstKind::IdentifierReference(id) => {
            return id.name == "process" && matches!(parent, Some(AstKind::ExpressionStatement(_)));
        }
        AstKind::StaticMemberExpression(m) => (&m.object, m.property.name == "process"),
        AstKind::ComputedMemberExpression(m) => (&m.object, direct_id(&m.expression, "process")),
        _ => return false,
    };
    let outer = if direct_id(object, "process") {
        parent
    } else if direct_id(object, "global") && process_property {
        grandparent()
    } else {
        return false;
    };
    // The plugin skips an outer computed property without an identifier name.
    !matches!(outer, Some(AstKind::ComputedMemberExpression(m)) if !matches!(m.expression, Expression::Identifier(_)))
}
