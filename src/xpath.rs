//! Compile a bounded XPath subset once per configured rule. Evaluate predicates
//! on Apex calls during built-in rule traversal without materializing an XML tree.
use crate::{
    config::CustomRule,
    rules::{Ctx, helpers},
    suppress,
};
use std::cell::OnceCell;
use tree_sitter::{Node, Point};

mod parser;

#[derive(Debug, Clone)]
pub(crate) struct Query(Vec<Predicate>);

#[derive(Debug, Clone)]
enum Predicate {
    And(Vec<Self>),
    Or(Vec<Self>),
    Not(Box<Self>),
    Name(Attribute, TextTest),
    Size(Size, Comparison, usize),
}

#[derive(Debug, Clone, Copy)]
enum Attribute {
    Method,
    Full,
    LowerMethod,
    LowerFull,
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
struct Call<'a, 't, 'c> {
    node: Node<'t>,
    ctx: &'c Ctx<'a, 't>,
    name: &'a str,
    full: OnceCell<String>,
    lower_method: OnceCell<String>,
    lower_full: OnceCell<String>,
    inputs: OnceCell<usize>,
}

impl Call<'_, '_, '_> {
    fn attribute(&self, attr: Attribute) -> &str {
        match attr {
            Attribute::Method => self.name,
            Attribute::Full => self
                .full
                .get_or_init(|| qualified(self.node, self.name, self.ctx)),
            Attribute::LowerMethod => self.lower_method.get_or_init(|| self.name.to_lowercase()),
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
    fn matches(&self, call: &Call<'_, '_, '_>) -> bool {
        match self {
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
    call: Node,
    ctx: &Ctx,
    queries: &[(&'a CustomRule, &Query)],
    out: &mut Vec<(Point, &'a CustomRule)>,
) {
    let Some(method) = call.child_by_field_name("name") else {
        return;
    };
    let call_info = Call {
        node: call,
        ctx,
        name: ctx.text(method),
        full: OnceCell::new(),
        lower_method: OnceCell::new(),
        lower_full: OnceCell::new(),
        inputs: OnceCell::new(),
    };
    for &(rule, query) in queries {
        if !query.0.iter().all(|p| p.matches(&call_info)) {
            continue;
        }
        if ctx.may_suppress && suppress::by_annotation(call, &rule.name, &rule.name, ctx) {
            continue;
        }
        out.push((call.start_position(), rule));
    }
}
