//! A port of PMD's `CognitiveComplexityVisitor`, quirks included:
//!
//! - `if` and loops add 1 plus the nesting level; `else if` and `else` add 1.
//! - Each run of `&&` or `||` adds 1. A run only ends at a statement of a
//!   block (or a body that isn't a block) or at `!`, so it carries across an
//!   empty block, a trigger's top-level statements and field initializers.
//! - A call to a method with the current method's name (case-sensitive, any
//!   receiver) counts as recursion, and raises the nesting level for the rest
//!   of the walk.
//!
//! A class's total is one walk over the class with one state, so nesting
//! raised by recursion carries into later members. PMD visits nested classes
//! first, then fields, then properties, then methods, constructors and
//! initializers in source order. Each method is also scored on its own, from a
//! fresh state: the same walk gives that score, because the carried nesting
//! only adds to the structures inside the method.

use crate::rules::prelude::*;
use tree_sitter::TreeCursor;

pub struct CognitiveComplexity;

struct Walk<'a, 'c, 't> {
    ctx: &'c Ctx<'a, 't>,
    complexity: usize,
    nesting: usize,
    /// Structures (`if`, loops, ...) seen, each of which adds the nesting level.
    structures: usize,
    /// The current run of boolean operators: `&&`, `||` or none.
    op: Option<&'a str>,
    /// The current method's name, for recursion.
    method: &'a str,
    /// Cursors to reuse (`Node::walk` allocates), one per level in use.
    pool: Vec<TreeCursor<'t>>,
}

impl<'a, 'c, 't> Walk<'a, 'c, 't> {
    fn structure(&mut self) {
        self.complexity += 1 + self.nesting;
        self.structures += 1;
        self.nesting += 1;
    }

    fn hybrid(&mut self) {
        self.complexity += 1;
        self.nesting += 1;
    }

    fn boolean(&mut self, op: Option<&'a str>) {
        if self.op != op {
            if op.is_some() {
                self.complexity += 1;
            }
            self.op = op;
        }
    }

    /// A cursor on `n`'s first child, from the pool.
    fn first_child(&mut self, n: Node<'t>) -> Option<TreeCursor<'t>> {
        if n.child_count() == 0 {
            return None;
        }
        let mut c = self.pool.pop().unwrap_or_else(|| n.walk());
        c.reset(n);
        c.goto_first_child().then_some(c)
    }

    fn children(&mut self, n: Node<'t>) {
        let Some(mut c) = self.first_child(n) else {
            return;
        };
        loop {
            let ch = c.node();
            if ch.is_named() {
                self.visit(ch);
            }
            if !c.goto_next_sibling() {
                break;
            }
        }
        self.pool.push(c);
    }

    /// A block's statements each end the current run of boolean operators.
    fn block(&mut self, n: Node<'t>) {
        let Some(mut c) = self.first_child(n) else {
            return;
        };
        loop {
            let ch = c.node();
            if ch.is_named() && !is_comment(ch) {
                self.op = None;
                self.visit(ch);
            }
            if !c.goto_next_sibling() {
                break;
            }
        }
        self.pool.push(c);
    }

    /// The body of an `if`, `else` or loop, which PMD wraps in a block.
    fn body(&mut self, n: Node<'t>) {
        if n.k() != "block" {
            self.op = None;
        }
        self.visit(n);
    }

    fn visit(&mut self, n: Node<'t>) {
        match n.k() {
            "block" | "constructor_body" => self.block(n),
            "if_statement" => self.visit_if(n),
            "for_statement" | "enhanced_for_statement" | "while_statement" | "do_statement" => {
                self.structure();
                self.visit_loop(n);
                self.nesting -= 1;
            }
            "catch_clause" | "ternary_expression" | "switch_expression" => {
                self.structure();
                self.children(n);
                self.nesting -= 1;
            }
            "binary_expression" => {
                if let Some(op @ ("&&" | "||")) = binary_op(n, self.ctx) {
                    self.boolean(Some(op));
                }
                self.children(n);
            }
            "unary_expression" => {
                if self.ctx.text(n).starts_with('!') {
                    self.boolean(None);
                }
                self.children(n);
            }
            "method_invocation" => {
                if n.child_by_field_name("name")
                    .is_some_and(|m| self.ctx.text(m) == self.method)
                {
                    // Never undone, like PMD.
                    self.structure();
                }
                self.children(n);
            }
            _ => self.children(n),
        }
    }

    /// A loop's parts in PMD's order: the body comes after the condition (also
    /// in `do ... while`) but before a `for` loop's update and a for-each
    /// loop's iterable.
    fn visit_loop(&mut self, n: Node<'t>) {
        let Some(mut c) = self.first_child(n) else {
            return;
        };
        let mut body = None;
        let mut late = vec![];
        loop {
            let ch = c.node();
            match c.field_name() {
                Some("body") => body = Some(ch),
                Some("update" | "value") => late.push(ch),
                _ if ch.is_named() => self.visit(ch),
                _ => {}
            }
            if !c.goto_next_sibling() {
                break;
            }
        }
        self.pool.push(c);
        if let Some(b) = body {
            self.body(b);
        }
        for ch in late {
            self.visit(ch);
        }
    }

    /// PMD flattens `if` / `else if` / `else` into one statement.
    fn visit_if(&mut self, n: Node<'t>) {
        let mut cur = n;
        let mut first = true;
        loop {
            if first {
                self.structure();
                first = false;
            } else {
                self.hybrid();
            }
            if let Some(cond) = cur.child_by_field_name("condition") {
                self.visit(cond);
            }
            if let Some(cons) = cur.child_by_field_name("consequence") {
                self.body(cons);
            }
            self.nesting -= 1;
            match cur.child_by_field_name("alternative") {
                Some(alt) if alt.k() == "if_statement" => cur = alt,
                Some(alt) => {
                    self.hybrid();
                    self.body(alt);
                    self.nesting -= 1;
                    break;
                }
                None => break,
            }
        }
    }

    /// Visits a method-like member and returns its score from a fresh state.
    fn member(&mut self, name: &'a str, body: Node<'t>) -> usize {
        let (start, carried, structures) = (self.complexity, self.nesting, self.structures);
        self.method = name;
        self.visit(body);
        let own = self.complexity - start;
        own - carried * (self.structures - structures)
    }
}

/// A scored method, constructor, accessor or static initializer.
struct Scored<'t> {
    anchor: Node<'t>,
    what: &'static str,
    signature: String,
    score: usize,
    /// Counts toward the class's "highest" (accessors don't).
    method: bool,
}

/// Types PMD prints with their canonical case when written alone.
const PRIMITIVES: &[&str] = &[
    "Blob", "Boolean", "Date", "Datetime", "Decimal", "Double", "Id", "Integer", "Long", "Object",
    "String", "Time",
];

/// A type as PMD prints it in a signature: `Map<String, Integer>`, and
/// `String` for `string` (but not inside `List<string>` or `string[]`).
fn type_name(t: Node, ctx: &Ctx) -> String {
    let s: String = ctx.text(t).chars().filter(|c| !c.is_whitespace()).collect();
    if let Some(p) = PRIMITIVES.iter().find(|p| p.eq_ignore_ascii_case(&s)) {
        return (*p).to_string();
    }
    s.replace(',', ", ")
}

fn signature(name: &str, params: Option<Node>, ctx: &Ctx) -> String {
    let mut types = vec![];
    if let Some(p) = params {
        let mut c = p.walk();
        for fp in p.named_children(&mut c) {
            if let Some(t) = fp.child_by_field_name("type") {
                types.push(type_name(t, ctx));
            }
        }
    }
    format!("{name}({})", types.join(", "))
}

/// Walks a class's members in PMD's order, collecting its direct members'
/// scores when `out` is given.
fn walk_class<'a, 't>(
    class: Node<'t>,
    w: &mut Walk<'a, '_, 't>,
    mut out: Option<&mut Vec<Scored<'t>>>,
) where
    't: 'a,
{
    let Some(body) = class.child_by_field_name("body") else {
        return;
    };
    let class_name = name_of(class, w.ctx).unwrap_or("");
    let mut c = body.walk();
    let members: Vec<Node<'t>> = body.named_children(&mut c).collect();
    let is_property = |m: &Node| {
        let mut c = m.walk();
        m.named_children(&mut c)
            .any(|x| x.kind() == "accessor_list")
    };
    for m in members.iter().filter(|m| m.kind() == "class_declaration") {
        walk_class(*m, w, None);
    }
    for m in members.iter().filter(|m| m.kind() == "field_declaration") {
        if !is_property(m) {
            w.visit(*m);
        }
    }
    for m in members.iter().filter(|m| m.kind() == "field_declaration") {
        if !is_property(m) {
            continue;
        }
        let ty = m.child_by_field_name("type");
        let pname = m
            .child_by_field_name("declarator")
            .and_then(|d| d.child_by_field_name("name"))
            .map_or("", |p| w.ctx.text(p));
        let mut c = m.walk();
        let Some(list) = m
            .named_children(&mut c)
            .find(|x| x.kind() == "accessor_list")
        else {
            continue;
        };
        let mut c = list.walk();
        for acc in list.named_children(&mut c) {
            let Some(b) = acc.child_by_field_name("body") else {
                continue;
            };
            let score = w.member("", b);
            if let Some(out) = out.as_deref_mut() {
                let setter = acc
                    .child_by_field_name("accessor")
                    .is_some_and(|a| a.kind() == "set");
                let param = if setter {
                    ty.map(|t| type_name(t, w.ctx)).unwrap_or_default()
                } else {
                    String::new()
                };
                out.push(Scored {
                    anchor: acc,
                    what: "method",
                    signature: format!("__sfdc_{pname}({param})"),
                    score,
                    method: false,
                });
            }
        }
    }
    for m in &members {
        let (what, name, params, b) = match m.kind() {
            "method_declaration" => (
                "method",
                name_of(*m, w.ctx).unwrap_or(""),
                true,
                m.child_by_field_name("body"),
            ),
            // Named like the class, as PMD spells it.
            "constructor_declaration" => (
                "constructor",
                class_name,
                true,
                m.child_by_field_name("body"),
            ),
            "static_initializer" => ("method", "<clinit>", false, m.named_child(0)),
            // An instance initializer counts toward the class but isn't a method.
            "block" => {
                w.visit(*m);
                continue;
            }
            _ => continue,
        };
        let Some(b) = b else {
            continue;
        };
        let score = w.member(name, b);
        if let Some(out) = out.as_deref_mut() {
            let signature = if params {
                signature(name, m.child_by_field_name("parameters"), w.ctx)
            } else {
                format!("{name}()")
            };
            out.push(Scored {
                anchor: m.child_by_field_name("name").unwrap_or(*m),
                what,
                signature,
                score,
                method: true,
            });
        }
    }
}

impl Rule for CognitiveComplexity {
    fn meta(&self) -> &'static Meta {
        &Meta {
            code: "AL304",
            name: "CognitiveComplexity",
            category: Category::Design,
            severity: Severity::Warning,
            description: "Methods (15+ by default) and classes (50+ in total) with deeply nested or tangled logic are hard to understand.",
            kinds: &["class_declaration", "trigger_declaration"],
        }
    }

    fn check(&self, node: Node, ctx: &mut Ctx) {
        let opts = &ctx.options.cognitive_complexity;
        let (method_level, class_level) = (opts.method_report_level, opts.class_report_level);
        let name = name_of(node, ctx).unwrap_or("?");
        let anchor = node.child_by_field_name("name").unwrap_or(node);
        let mut w = Walk {
            ctx,
            complexity: 0,
            nesting: 0,
            structures: 0,
            op: None,
            method: name,
            pool: vec![],
        };
        if node.kind() == "trigger_declaration" {
            // The trigger body isn't a block to PMD: its statements don't end
            // a run of boolean operators.
            if let Some(block) = node
                .child_by_field_name("body")
                .and_then(|b| b.named_child(0))
            {
                w.children(block);
            }
            let score = w.complexity;
            if score >= method_level {
                ctx.report(
                    anchor,
                    format!(
                        "The trigger '{name}' has a cognitive complexity of {score}, current threshold is {method_level}"
                    ),
                );
            }
            return;
        }
        w.method = "";
        let mut scored = vec![];
        walk_class(node, &mut w, Some(&mut scored));
        let total = w.complexity;
        for s in &scored {
            if s.score >= method_level {
                ctx.report(
                    s.anchor,
                    format!(
                        "The {} '{}' has a cognitive complexity of {}, current threshold is {method_level}",
                        s.what, s.signature, s.score
                    ),
                );
            }
        }
        if total >= class_level {
            let highest = scored
                .iter()
                .filter(|s| s.method)
                .map(|s| s.score)
                .max()
                .unwrap_or(0);
            ctx.report(
                anchor,
                format!(
                    "The class '{name}' has a total cognitive complexity of {total} (highest {highest}), current threshold is {class_level}"
                ),
            );
        }
    }
}
