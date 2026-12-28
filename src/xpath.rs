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
mod message;
mod parser;

#[derive(serde::Deserialize, serde::Serialize)]
#[serde(untagged)]
pub(crate) enum Property {
    Text(String),
    Strings(Vec<String>),
    Integer(i32),
    Boolean(bool),
}
use context::{Flag, Scope, Step};

#[derive(Debug, Clone)]
pub(crate) struct Query {
    root: Scope,
    message: Option<message::Message>,
    filters: Vec<Predicate>,
}

#[derive(Debug, Clone)]
enum Predicate {
    Constant(bool),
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
    LowerRaw,
}

#[derive(Debug, Clone)]
enum TextTest {
    Equals(Vec<String>),
    Different(String),
    Contains(String),
    Prefix(String),
    Suffix(String),
    Matches(Box<regex::Regex>),
}

#[derive(Debug, Clone, Copy)]
enum Size {
    Inputs,
    Children,
    ReferenceSiblings,
    Returns,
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
    lower_raw: OnceCell<String>,
    inputs: OnceCell<usize>,
    returns: OnceCell<usize>,
}

impl<'a, 't, 'c> Subject<'a, 't, 'c> {
    fn new(node: Node<'t>, ctx: &'c Ctx<'a, 't>) -> Self {
        let raw = helpers::name_of(node, ctx).unwrap_or_default();
        let name = match node.kind() {
            "query_expression" => Cow::Borrowed(
                ctx.text(node)
                    .strip_prefix('[')
                    .and_then(|s| s.strip_suffix(']'))
                    .unwrap_or_default()
                    .trim(),
            ),
            "string_literal" => Cow::Borrowed(
                ctx.text(node)
                    .strip_prefix('\'')
                    .and_then(|s| s.strip_suffix('\''))
                    .unwrap_or_default(),
            ),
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
            lower_raw: OnceCell::new(),
            inputs: OnceCell::new(),
            returns: OnceCell::new(),
        }
    }

    fn accepts(&self, filters: &[Predicate]) -> bool {
        filters.iter().all(|p| p.matches(self))
    }

    fn attribute(&self, attr: Attribute) -> &str {
        match attr {
            Attribute::Name => &self.name,
            Attribute::LowerRaw => self
                .lower_raw
                .get_or_init(|| self.attribute(Attribute::Raw).to_lowercase()),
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
            Size::ReferenceSiblings => match self.node.child_by_field_name("object") {
                Some(_) => inputs,
                None => 0,
            },
            Size::Returns => *self.returns.get_or_init(|| {
                let mut count = 0;
                helpers::any_descendant(self.node, true, |node| {
                    if node.kind() == "return_statement"
                        && helpers::enclosing(node, context::METHODS) == Some(self.node)
                    {
                        count += 1;
                    }
                    false
                });
                count
            }),
            // PMD adds a receiver child even for unqualified calls.
            Size::Children => inputs + 1,
        }
    }
}

impl Predicate {
    fn matches(&self, call: &Subject<'_, '_, '_>) -> bool {
        match self {
            Self::Constant(value) => *value,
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
                    TextTest::Matches(pattern) => pattern.is_match(value),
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

type Binding<'a> = (&'a CustomRule, &'a Query);

/// Build only for selected XPath rules. As with built-in rules, cover all
/// tree-sitter IDs that share the same named kind.
#[derive(Default)]
pub(crate) struct Dispatch<'a>(Vec<Vec<Binding<'a>>>);

impl<'a> FromIterator<Binding<'a>> for Dispatch<'a> {
    fn from_iter<T: IntoIterator<Item = Binding<'a>>>(iter: T) -> Self {
        let mut rules = iter.into_iter().peekable();
        if rules.peek().is_none() {
            return Self::default();
        }
        let lang = crate::language();
        let mut slots = vec![Vec::new(); lang.node_kind_count()];
        for binding in rules {
            let kinds: &[&str] = match binding.1.root {
                Scope::Call => &["method_invocation"],
                Scope::Class => &["class_declaration"],
                Scope::Annotation => &["annotation"],
                Scope::Method => context::METHODS,
                Scope::Trigger => &["trigger_declaration"],
                Scope::Return => &["return_statement"],
                Scope::Variables => &["local_variable_declaration"],
                Scope::Soql => &["query_expression"],
                Scope::StringLiteral => &["string_literal"],
                Scope::EnclosingClass | Scope::Modifiers => unreachable!("predicate-only scope"),
            };
            for (id, slot) in slots.iter_mut().enumerate() {
                if lang
                    .node_kind_for_id(id as u16)
                    .is_some_and(|kind| kinds.contains(&kind))
                {
                    slot.push(binding);
                }
            }
        }
        Self(slots)
    }
}

impl<'a> Dispatch<'a> {
    pub(crate) fn is_empty(&self) -> bool {
        self.0.is_empty()
    }
    pub(crate) fn get(&self, id: usize) -> Option<&[Binding<'a>]> {
        match self.0.get(id)?.as_slice() {
            [] => None,
            queries => Some(queries),
        }
    }
}

pub(crate) fn check<'a>(
    node: Node,
    ctx: &Ctx,
    queries: &[(&'a CustomRule, &Query)],
    out: &mut Vec<(Point, &'a CustomRule, String)>,
) {
    match node.kind() {
        "query_expression"
            if node
                .named_child(0)
                .is_none_or(|n| n.kind() != "soql_query_body") =>
        {
            return;
        }
        "string_literal" => {
            // PMD omits annotation arguments and query text, but visits Apex binds.
            if let Some(parent) = helpers::enclosing(
                node,
                &["annotation", "query_expression", "bound_apex_expression"],
            ) && parent.kind() != "bound_apex_expression"
            {
                return;
            }
        }
        _ => {}
    }
    let subject = Subject::new(node, ctx);
    for &(rule, query) in queries {
        if !subject.accepts(&query.filters) {
            continue;
        }
        if ctx.may_suppress && suppress::by_annotation(node, &rule.name, &rule.name, ctx) {
            continue;
        }
        // PMD starts class findings at the keyword, after any annotations.
        let location = match node.kind() {
            "method_declaration" => node.child_by_field_name("type").unwrap_or(node),
            "constructor_declaration" => node.child_by_field_name("name").unwrap_or(node),
            "class_declaration" => {
                let mut cursor = node.walk();
                node.children(&mut cursor)
                    .find(|n| n.kind() == "class")
                    .unwrap_or(node)
            }
            _ => node,
        };
        let message = match &query.message {
            Some(template) => {
                let image = match query.root {
                    Scope::Trigger => subject.attribute(Attribute::Raw),
                    Scope::Variables | Scope::Return | Scope::Soql => "null",
                    _ => subject.attribute(Attribute::Name),
                };
                template.render(image)
            }
            None => rule.message.clone(),
        };
        out.push((location.start_position(), rule, message));
    }
}

#[cfg(test)]
mod tests {
    use crate::{Workspace, config::Config, language};
    use std::path::Path;

    #[test]
    fn call_rules_skip_unselected_node_kinds() {
        let config = Config::parse(
            r#"
            [[xpath]]
            name = "LogCalls"
            expression = "//MethodCallExpression[LiteralExpression[@String=true()]]"
            message = "Check arguments"
        "#,
            Path::new("."),
        )
        .unwrap();
        let workspace = Workspace::new(config).unwrap();
        let linter = workspace.linter();
        let lang = language();
        let lookup = |kind| linter.xpath.get(lang.id_for_node_kind(kind, true) as usize);
        assert_eq!(lookup("method_invocation").unwrap().len(), 1);
        assert!(lookup("string_literal").is_none());
        assert!(lookup("query_expression").is_none());
    }
}
