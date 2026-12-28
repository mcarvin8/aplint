//! Compile a bounded XPath subset once per configured rule. Evaluate predicates
//! during built-in rule traversal without materializing an XML tree.
use crate::{
    config::CustomRule,
    rules::{Ctx, helpers},
    suppress,
};
use std::{borrow::Cow, cell::OnceCell};
use tree_sitter::{Node, Point};

mod context;
mod parser;
use context::{Flag, Scope, Step};

#[derive(Debug, Clone)]
pub(crate) struct Query {
    root: Scope,
    filters: Vec<Predicate>,
}

#[derive(Debug, Clone)]
enum Predicate {
    And(Vec<Self>),
    Or(Vec<Self>),
    Not(Box<Self>),
    Name(Attribute, TextTest),
    Size(Size, Comparison, usize),
    Exists(Step, Vec<Self>),
    Flag(Flag, bool),
}

#[derive(Debug, Clone, Copy)]
enum Attribute {
    Name,
    Full,
    LowerName,
    LowerFull,
    Raw,
}

#[derive(Debug, Clone)]
enum TextTest {
    Equals(Vec<String>),
    Different(String),
    Contains(String),
    Prefix(String),
    Suffix(String),
}

#[derive(Debug, Clone, Copy)]
enum Size {
    Inputs,
    Children,
}

#[derive(Debug, Clone, Copy)]
enum Comparison {
    Eq,
    Ne,
    Lt,
    Le,
    Gt,
    Ge,
}

// Compute expensive attributes at most once per call, shared across all rules.
struct Subject<'a, 't, 'c> {
    node: Node<'t>,
    ctx: &'c Ctx<'a, 't>,
    name: Cow<'a, str>,
    full: OnceCell<String>,
    lower_name: OnceCell<String>,
    lower_full: OnceCell<String>,
    inputs: OnceCell<usize>,
}

impl<'a, 't, 'c> Subject<'a, 't, 'c> {
    fn new(node: Node<'t>, ctx: &'c Ctx<'a, 't>) -> Self {
        let raw = helpers::name_of(node, ctx).unwrap_or_default();
        let name = match node.kind() {
            "annotation" => Cow::Borrowed(helpers::annotation_correction(raw).unwrap_or(raw)),
            "trigger_declaration" => Cow::Borrowed("invoke"),
            "static_initializer" => Cow::Borrowed("<clinit>"),
            "accessor_declaration" => {
                let property = helpers::enclosing(node, &["field_declaration"])
                    .and_then(|field| field.child_by_field_name("declarator"))
                    .and_then(|decl| helpers::name_of(decl, ctx))
                    .unwrap_or_default();
                Cow::Owned(format!("__sfdc_{property}"))
            }
            _ => Cow::Borrowed(raw),
        };
        Self {
            node,
            ctx,
            name,
            full: OnceCell::new(),
            lower_name: OnceCell::new(),
            lower_full: OnceCell::new(),
            inputs: OnceCell::new(),
        }
    }

    fn accepts(&self, filters: &[Predicate]) -> bool {
        filters.iter().all(|p| p.matches(self))
    }

    fn attribute(&self, attr: Attribute) -> &str {
        match attr {
            Attribute::Name => &self.name,
            Attribute::Raw => helpers::name_of(self.node, self.ctx).unwrap_or_default(),
            Attribute::Full => self
                .full
                .get_or_init(|| qualified(self.node, &self.name, self.ctx)),
            Attribute::LowerName => self.lower_name.get_or_init(|| self.name.to_lowercase()),
            Attribute::LowerFull => self
                .lower_full
                .get_or_init(|| self.attribute(Attribute::Full).to_lowercase()),
        }
    }

    fn size(&self, size: Size) -> usize {
        let inputs = *self.inputs.get_or_init(|| {
            let Some(args) = self.node.child_by_field_name("arguments") else {
                return 0;
            };
            let mut cursor = args.walk();
            args.named_children(&mut cursor)
                .filter(|n| !helpers::is_comment(*n))
                .count()
        });
        match size {
            Size::Inputs => inputs,
            // PMD adds a receiver child even for unqualified calls.
            Size::Children => inputs + 1,
        }
    }
}

impl Predicate {
    fn matches(&self, call: &Subject<'_, '_, '_>) -> bool {
        match self {
            Self::Exists(step, filters) => call.exists(*step, filters),
            Self::Flag(flag, expected) => call.flag(*flag) == *expected,
            Self::And(terms) => terms.iter().all(|p| p.matches(call)),
            Self::Or(terms) => terms.iter().any(|p| p.matches(call)),
            Self::Not(term) => !term.matches(call),
            Self::Name(attr, test) => {
                let value = call.attribute(*attr);
                match test {
                    TextTest::Equals(values) => values.iter().any(|s| s == value),
                    TextTest::Different(s) => value != s,
                    TextTest::Contains(s) => value.contains(s),
                    TextTest::Prefix(s) => value.starts_with(s),
                    TextTest::Suffix(s) => value.ends_with(s),
                }
            }
            Self::Size(size, op, expected) => {
                let actual = call.size(*size);
                match op {
                    Comparison::Eq => actual == *expected,
                    Comparison::Ne => actual != *expected,
                    Comparison::Lt => actual < *expected,
                    Comparison::Le => actual <= *expected,
                    Comparison::Gt => actual > *expected,
                    Comparison::Ge => actual >= *expected,
                }
            }
        }
    }
}

// Like PMD, stop at a computed receiver or this. Keep field names after it.
fn qualified(call: Node, name: &str, ctx: &Ctx) -> String {
    let mut parts = vec![name];
    let mut receiver = call.child_by_field_name("object");
    while let Some(node) = receiver {
        match node.kind() {
            "identifier" => {
                parts.push(ctx.text(node));
                break;
            }
            "field_access" => {
                if let Some(field) = node.child_by_field_name("field") {
                    parts.push(ctx.text(field));
                }
                receiver = node.child_by_field_name("object");
            }
            _ => break,
        }
    }
    parts.reverse();
    parts.join(".")
}

pub(crate) fn check<'a>(
    node: Node,
    ctx: &Ctx,
    queries: &[(&'a CustomRule, &Query)],
    out: &mut Vec<(Point, &'a CustomRule)>,
) {
    let scope = if node.kind() == "class_declaration" {
        Scope::Class
    } else {
        Scope::Call
    };
    let subject = Subject::new(node, ctx);
    for &(rule, query) in queries {
        if query.root != scope || !subject.accepts(&query.filters) {
            continue;
        }
        if ctx.may_suppress && suppress::by_annotation(node, &rule.name, &rule.name, ctx) {
            continue;
        }
        // PMD starts class findings at the keyword, after any annotations.
        let location = if scope == Scope::Class {
            let mut cursor = node.walk();
            node.children(&mut cursor)
                .find(|n| n.kind() == "class")
                .unwrap_or(node)
        } else {
            node
        };
        out.push((location.start_position(), rule));
    }
}
