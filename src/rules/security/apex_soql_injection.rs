//! A port of PMD's ApexSOQLInjectionRule, including its quirks: variables are
//! tracked per class by name (not by scope), declarations are processed in a
//! fixed order, and only `Database.query` and `Database.countQuery` are checked.

use std::collections::{HashMap, HashSet};

use crate::rules::prelude::*;

pub struct ApexSOQLInjection;

/// Types that can't carry a quote, lowercased.
const SAFE_TYPES: &[&str] = &[
    "double",
    "long",
    "decimal",
    "boolean",
    "id",
    "integer",
    "sobjecttype",
    "schema.sobjecttype",
    "sobjectfield",
    "schema.sobjectfield",
];

/// A variable as PMD names it: defining type, then `obj.name` or `name`.
type Key<'a> = (usize, &'a str, &'a str);

fn unparen(mut n: Node) -> Node {
    while n.kind() == "parenthesized_expression" {
        match n.named_child(0) {
            Some(c) => n = c,
            None => break,
        }
    }
    n
}

fn is_safe_type(ty: &str) -> bool {
    let ty: String = ty.chars().filter(|c| !c.is_whitespace()).collect();
    SAFE_TYPES.iter().any(|s| eq_ci(s, &ty))
}

/// PMD's `VariableExpression`: a name, or a field read.
fn is_var(n: Node) -> bool {
    matches!(n.kind(), "identifier" | "field_access")
}

/// `a`, `a.b` or `a.b.c` made only of names (PMD's `ReferenceExpression`).
fn is_reference(n: Node) -> bool {
    match n.kind() {
        "identifier" | "this" => true,
        "field_access" => n.child_by_field_name("object").is_some_and(is_reference),
        _ => false,
    }
}

fn var_key<'a>(dt: usize, n: Node, ctx: &Ctx<'a, '_>) -> Option<Key<'a>> {
    match n.kind() {
        "identifier" => Some((dt, "", ctx.text(n))),
        "field_access" => {
            let field = ctx.text(n.child_by_field_name("field")?);
            // Only a single-name object is part of the key.
            let obj = n
                .child_by_field_name("object")
                .filter(|o| o.kind() == "identifier")
                .map_or("", |o| ctx.text(o));
            Some((dt, obj, field))
        }
        _ => None,
    }
}

fn is_literal(n: Node) -> bool {
    matches!(
        n.kind(),
        "string_literal" | "int" | "decimal_floating_point_literal" | "boolean" | "null_literal"
    )
}

/// Integer, Double or Boolean literal (not Long or Decimal).
fn is_safe_number(n: Node, ctx: &Ctx) -> bool {
    let t = ctx.text(n);
    match n.kind() {
        "int" => !t.ends_with(['l', 'L']),
        "decimal_floating_point_literal" => t.ends_with(['d', 'D']),
        "boolean" => true,
        _ => false,
    }
}

/// A string literal matching PMD's `^select[\s]+?.*?$` (case-insensitive).
fn is_select_string(n: Node, ctx: &Ctx) -> bool {
    if n.kind() != "string_literal" {
        return false;
    }
    let t = ctx.text(n);
    let s = t.get(1..t.len().saturating_sub(1)).unwrap_or("");
    s.get(..6).is_some_and(|p| p.eq_ignore_ascii_case("select"))
        && s[6..].starts_with(|c: char| c.is_whitespace())
        && !s.contains(['\n', '\r'])
}

/// PMD's `BinaryExpression`: arithmetic and bitwise operators, not comparisons
/// or `&&`/`||` (those are `BooleanExpression`).
fn is_binary(n: Node, ctx: &Ctx) -> bool {
    n.kind() == "binary_expression"
        && matches!(
            binary_op(n, ctx),
            Some("+" | "-" | "*" | "/" | "%" | "<<" | ">>" | ">>>" | "&" | "|" | "^")
        )
}

fn is_escape(n: Node, ctx: &Ctx) -> bool {
    is_call(n, ctx, "String", &["escapeSingleQuotes"])
}

#[derive(Default)]
struct State<'a> {
    safe: HashSet<Key<'a>>,
    /// `true`: assigned a SELECT literal; `false`: a SELECT built from unsafe parts.
    select: HashMap<Key<'a>, bool>,
}

impl<'a> State<'a> {
    /// PMD's `findSanitizedVariables` and `findSelectContainingVariables`.
    fn declare(
        &mut self,
        dt: usize,
        left: Key<'a>,
        init: Option<Node>,
        ty: Option<Node>,
        ctx: &Ctx<'a, '_>,
    ) {
        if let Some(init) = init.map(unparen) {
            if is_safe_number(init, ctx) {
                self.safe.insert(left);
            } else if init.kind() == "string_literal" {
                if is_select_string(init, ctx) {
                    self.select.insert(left, true);
                } else {
                    self.safe.insert(left);
                }
            } else if is_escape(init, ctx) {
                self.safe.insert(left);
            } else if is_binary(init, ctx) {
                self.check_select(dt, left, init, ctx);
            }
        }
        if ty.is_some_and(|t| is_safe_type(ctx.text(t))) {
            self.safe.insert(left);
        }
    }

    /// PMD's `recursivelyCheckForSelect`, which looks at the first operand of
    /// each kind.
    fn check_select(&mut self, dt: usize, var: Key<'a>, node: Node, ctx: &Ctx<'a, '_>) {
        let ops: Vec<Node> = ["left", "right"]
            .iter()
            .filter_map(|f| node.child_by_field_name(f).map(unparen))
            .collect();
        if let Some(b) = ops.iter().find(|o| is_binary(**o, ctx)) {
            self.check_select(dt, var, *b, ctx);
        }
        let mut safe = ops
            .iter()
            .find(|o| is_var(**o))
            .and_then(|v| var_key(dt, *v, ctx))
            .is_some_and(|k| self.safe.contains(&k));
        if ops
            .iter()
            .find(|o| o.kind() == "method_invocation")
            .is_some_and(|m| is_escape(*m, ctx))
        {
            safe = true;
        }
        if binary_op(node, ctx) == Some("+") && ops.iter().all(|o| is_literal(*o)) {
            safe = true;
        }
        match ops.iter().find(|o| is_literal(**o)) {
            Some(l) if is_select_string(*l, ctx) => {
                if safe {
                    self.safe.insert(var);
                } else {
                    self.select.insert(var, false);
                }
            }
            Some(_) => {}
            None if !safe => {
                self.select.insert(var, false);
            }
            None => {}
        }
    }
}

fn declarators(d: Node) -> Vec<Node> {
    let mut c = d.walk();
    d.children_by_field_name("declarator", &mut c).collect()
}

/// The nodes PMD's rule looks at, each with the id of its defining type.
#[derive(Default)]
struct Collected<'t> {
    params: Vec<(usize, Node<'t>)>,
    fields: Vec<(usize, Node<'t>)>,
    locals: Vec<(usize, Node<'t>)>,
    assigns: Vec<(usize, Node<'t>)>,
    queries: Vec<(usize, Node<'t>)>,
}

fn collect<'t>(class: Node<'t>, ctx: &Ctx) -> Collected<'t> {
    let mut out = Collected::default();
    let mut stack = vec![(class, class.id())];
    while let Some((n, dt)) = stack.pop() {
        let list = match n.kind() {
            "formal_parameter" => Some(&mut out.params),
            "field_declaration" => Some(&mut out.fields),
            "local_variable_declaration" | "enhanced_for_statement" => Some(&mut out.locals),
            "assignment_expression" => Some(&mut out.assigns),
            "method_invocation" if is_query(n, ctx) => Some(&mut out.queries),
            _ => None,
        };
        if let Some(list) = list {
            list.push((dt, n));
        }
        // Children reversed, so nodes come off the stack in source order.
        let start = stack.len();
        let mut c = n.walk();
        for k in n.named_children(&mut c) {
            let kdt = if TYPE_DECLS.contains(&k.kind()) {
                k.id()
            } else {
                dt
            };
            stack.push((k, kdt));
        }
        stack[start..].reverse();
    }
    out
}

fn is_query(n: Node, ctx: &Ctx) -> bool {
    matches!(n.child_by_field_name("object"), Some(o) if o.kind() == "identifier")
        && is_call(n, ctx, "Database", &["query", "countQuery"])
}

/// Builds PMD's per-class state: parameters, then fields, then local
/// variables, then assignments, each in source order.
fn build_state<'a>(c: &Collected, ctx: &Ctx<'a, '_>) -> State<'a> {
    let mut st = State::default();
    for &(dt, p) in &c.params {
        let (Some(ty), Some(name)) = (p.child_by_field_name("type"), p.child_by_field_name("name"))
        else {
            continue;
        };
        if is_safe_type(ctx.text(ty)) {
            st.safe.insert((dt, "", ctx.text(name)));
        }
    }
    for &(dt, f) in &c.fields {
        for d in declarators(f) {
            if let Some(name) = d.child_by_field_name("name") {
                st.declare(
                    dt,
                    (dt, "", ctx.text(name)),
                    d.child_by_field_name("value"),
                    None,
                    ctx,
                );
            }
        }
    }
    for &(dt, l) in &c.locals {
        let ty = l.child_by_field_name("type");
        if l.kind() == "enhanced_for_statement" {
            if let Some(name) = l.child_by_field_name("name") {
                st.declare(dt, (dt, "", ctx.text(name)), None, ty, ctx);
            }
            continue;
        }
        for d in declarators(l) {
            if let Some(name) = d.child_by_field_name("name") {
                st.declare(
                    dt,
                    (dt, "", ctx.text(name)),
                    d.child_by_field_name("value"),
                    ty,
                    ctx,
                );
            }
        }
    }
    for &(dt, a) in &c.assigns {
        let left = a.child_by_field_name("left").map(unparen);
        if let Some(key) = left
            .filter(|l| is_var(*l))
            .and_then(|l| var_key(dt, l, ctx))
        {
            st.declare(dt, key, a.child_by_field_name("right"), None, ctx);
        }
    }
    st
}

/// A variable read inside a query argument.
struct Use<'a> {
    node: Node<'a>,
    /// In a ternary's condition, or an argument of `String.escapeSingleQuotes`
    /// or `String.join`.
    exempt: bool,
}

fn collect_uses<'a>(n: Node<'a>, exempt: bool, out: &mut Vec<Use<'a>>, ctx: &Ctx) {
    let n = unparen(n);
    match n.kind() {
        "identifier" => out.push(Use { node: n, exempt }),
        "field_access" => {
            out.push(Use { node: n, exempt });
            if let Some(o) = n
                .child_by_field_name("object")
                .filter(|o| !is_reference(*o))
            {
                collect_uses(o, exempt, out, ctx);
            }
        }
        "method_invocation" => {
            if let Some(o) = n
                .child_by_field_name("object")
                .filter(|o| !is_reference(*o))
            {
                collect_uses(o, exempt, out, ctx);
            }
            let safe_call = is_call(n, ctx, "String", &["escapeSingleQuotes", "join"]);
            for a in args(n) {
                collect_uses(a, safe_call, out, ctx);
            }
        }
        "ternary_expression" => {
            let mut c = n.walk();
            for (i, ch) in n.named_children(&mut c).enumerate() {
                if !is_comment(ch) {
                    collect_uses(ch, exempt || i == 0, out, ctx);
                }
            }
        }
        // Like PMD, an inline query's binds are reads; its field names aren't.
        "query_expression" => {
            let mut stack = vec![n];
            while let Some(q) = stack.pop() {
                let mut c = q.walk();
                for ch in q.named_children(&mut c) {
                    if ch.kind() == "bound_apex_expression" {
                        collect_uses(ch, exempt, out, ctx);
                    } else {
                        stack.push(ch);
                    }
                }
            }
        }
        _ => {
            let mut c = n.walk();
            for ch in n.named_children(&mut c) {
                if !is_comment(ch) {
                    collect_uses(ch, exempt, out, ctx);
                }
            }
        }
    }
}

impl Rule for ApexSOQLInjection {
    fn meta(&self) -> &'static Meta {
        &Meta {
            code: "AL601",
            name: "ApexSOQLInjection",
            category: Category::Security,
            severity: Severity::Error,
            description: "Dynamic SOQL built by concatenating unescaped input allows SOQL injection. Use bind variables or String.escapeSingleQuotes.",
            kinds: &["class_declaration"],
        }
    }

    fn check(&self, node: Node, ctx: &mut Ctx) {
        // PMD checks each class, nested ones included, unless it's a test or
        // system-level class. A class sees everything its nested classes
        // would, so only the outermost checked class needs to run.
        let checked = |c: Node| !is_test_class(c, ctx) && !is_system_level(c, ctx);
        if !checked(node) || ancestors(node).any(|a| a.kind() == "class_declaration" && checked(a))
        {
            return;
        }
        let c = collect(node, ctx);
        if c.queries.is_empty() {
            return;
        }
        let st = build_state(&c, ctx);
        let mut hits = vec![];
        for &(dt, q) in &c.queries {
            let args: Vec<Node> = args(q).into_iter().map(unparen).collect();
            for a in args.iter().filter(|a| is_binary(**a, ctx)) {
                let mut uses = vec![];
                collect_uses(*a, false, &mut uses, ctx);
                for u in uses {
                    let Some(k) = var_key(dt, u.node, ctx) else {
                        continue;
                    };
                    if st.select.get(&k) == Some(&true) || u.exempt || st.safe.contains(&k) {
                        continue;
                    }
                    hits.push(u.node);
                }
            }
            if let Some(v) = args.iter().find(|a| is_var(**a)) {
                if var_key(dt, *v, ctx).is_some_and(|k| st.select.get(&k) == Some(&false)) {
                    hits.push(*v);
                }
            }
        }
        for v in hits {
            let name = ctx.text(v);
            // PMD places a field read at its field name.
            let at = match v.kind() {
                "field_access" => v.child_by_field_name("field").unwrap_or(v),
                _ => v,
            };
            ctx.report(
                at,
                format!(
                    "Possible SOQL injection: '{name}' is concatenated into the query unescaped"
                ),
            );
        }
    }
}
