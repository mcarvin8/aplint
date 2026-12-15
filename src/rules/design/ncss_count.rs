//! A port of PMD's `NcssCountRule` and its `NcssVisitor`: non-commenting
//! source statements. Counted (as 1 each): types, methods (constructors,
//! property accessors and each `static { }` block too), field statements (not
//! properties), local variable statements (not in a `for (...)` header),
//! expression statements (not DML: PMD's AST has separate DML statements),
//! `this(...)` / `super(...)`, `if` branches and `else`, loops (a for-each
//! counts its variable too), `switch` and each `when`, `break`, `continue`,
//! `return`, `throw`, `catch` and `finally`. A trigger's body is scored as a
//! method named `invoke`.

use crate::rules::prelude::*;

pub struct NcssCount;

fn score(n: Node) -> i64 {
    match n.k() {
        "class_declaration"
        | "interface_declaration"
        | "enum_declaration"
        | "trigger_declaration"
        | "method_declaration"
        | "constructor_declaration"
        | "static_initializer"
        | "accessor_declaration"
        | "while_statement"
        | "do_statement"
        | "break_statement"
        | "continue_statement"
        | "return_statement"
        | "throw_statement"
        | "switch_expression"
        | "switch_rule"
        | "catch_clause"
        | "explicit_constructor_invocation" => 1,
        "enhanced_for_statement" => 2,
        // A variable in the `for (...)` header doesn't count; take back the 1
        // it scores below, saving a slow `Node::parent` per local variable.
        "for_statement" => {
            1 - i64::from(
                n.child_by_field_name("init")
                    .is_some_and(|i| i.k() == "local_variable_declaration"),
            )
        }
        "field_declaration" => {
            let mut c = n.walk();
            i64::from(!n.named_children(&mut c).any(|x| x.k() == "accessor_list"))
        }
        "local_variable_declaration" => 1,
        "expression_statement" => {
            i64::from(n.named_child(0).is_none_or(|e| e.k() != "dml_expression"))
        }
        "if_statement" => {
            1 + i64::from(
                n.child_by_field_name("alternative")
                    .is_some_and(|a| a.k() != "if_statement"),
            )
        }
        "try_statement" => {
            let mut c = n.walk();
            i64::from(n.named_children(&mut c).any(|x| x.k() == "finally_clause"))
        }
        _ => 0,
    }
}

/// Primitive type names as PMD prints them, whatever the source's case.
const PRIMITIVES: &[&str] = &[
    "Blob", "Boolean", "Date", "Datetime", "Decimal", "Double", "Id", "Integer", "Long", "Object",
    "String", "Time",
];

/// A parameter type as PMD prints it: a bare primitive in its canonical case
/// (`string` is `String`), anything else as written but with `, ` between
/// type arguments (`map<id, SObject>`).
fn type_name(t: Node, ctx: &Ctx) -> String {
    let compact: String = ctx.text(t).chars().filter(|c| !c.is_whitespace()).collect();
    let base = compact.trim_end_matches("[]");
    if let Some(canon) = PRIMITIVES.iter().find(|p| p.eq_ignore_ascii_case(base)) {
        return format!("{canon}{}", &compact[base.len()..]);
    }
    compact.replace(',', ", ")
}

/// An integer as Java's `MessageFormat` prints it: `1,040`.
fn grouped(n: i64) -> String {
    let digits = n.unsigned_abs().to_string();
    let mut out = String::new();
    for (i, d) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i) % 3 == 0 {
            out.push(',');
        }
        out.push(d);
    }
    if n < 0 {
        out.insert(0, '-');
    }
    out
}

fn signature(m: Node, ctx: &Ctx) -> String {
    let name = if m.kind() == "constructor_declaration" {
        "<init>"
    } else {
        name_of(m, ctx).unwrap_or("?")
    };
    let mut types = Vec::new();
    if let Some(params) = m.child_by_field_name("parameters") {
        let mut c = params.walk();
        for p in params.named_children(&mut c) {
            if let Some(t) = p.child_by_field_name("type") {
                types.push(type_name(t, ctx));
            }
        }
    }
    format!("{name}({})", types.join(","))
}

/// Nodes that can't hold statements (Apex has no lambdas or anonymous
/// classes), so the walk doesn't go into them.
fn holds_no_statements(n: Node, kind: &str) -> bool {
    kind.ends_with("_expression") && kind != "switch_expression"
        || matches!(
            kind,
            "expression_statement"
                | "local_variable_declaration"
                | "return_statement"
                | "throw_statement"
                | "break_statement"
                | "continue_statement"
                | "explicit_constructor_invocation"
                | "modifiers"
                | "formal_parameters"
                | "argument_list"
                | "switch_label"
                | "line_comment"
                | "block_comment"
        )
        // A field, not a property (whose accessors hold statements).
        || kind == "field_declaration" && score(n) == 1
}

fn is_type(kind: &str) -> bool {
    matches!(
        kind,
        "class_declaration" | "interface_declaration" | "enum_declaration" | "trigger_declaration"
    )
}

fn is_method(kind: &str) -> bool {
    matches!(
        kind,
        "method_declaration"
            | "constructor_declaration"
            | "static_initializer"
            | "accessor_declaration"
    )
}

/// A type or method being scored during the walk.
struct Frame<'t> {
    node: Node<'t>,
    /// Its own statements, without nested types and methods.
    own: i64,
    /// Everything below it.
    total: i64,
    /// Highest score of its methods (not property accessors), for types.
    highest: Option<i64>,
}

impl Rule for NcssCount {
    fn meta(&self) -> &'static Meta {
        &Meta {
            code: "AL309",
            name: "NcssCount",
            category: Category::Design,
            severity: Severity::Warning,
            description: "Methods with 40+ and classes with 500+ non-commenting source \
                          statements are hard to maintain.",
            kinds: &["parser_output"],
        }
    }

    /// One walk over the file scores every type and method: each node's score
    /// goes to the innermost type or method holding it, and a finished type or
    /// method adds its total to the one around it.
    fn check(&self, root: Node, ctx: &mut Ctx) {
        let mut frames: Vec<Frame> = Vec::new();
        let mut c = root.walk();
        if !c.goto_first_child() {
            return;
        }
        loop {
            let n = c.node();
            let kind = n.k();
            let s = score(n);
            if is_type(kind) || is_method(kind) {
                frames.push(Frame {
                    node: n,
                    own: s,
                    total: s,
                    highest: None,
                });
            } else if let Some(f) = frames.last_mut() {
                f.own += s;
                f.total += s;
            }
            if !holds_no_statements(n, kind) && c.goto_first_child() {
                continue;
            }
            // Leave finished nodes, closing their frames.
            loop {
                let done = c.node();
                if frames.last().is_some_and(|f| f.node == done) {
                    let f = frames.pop().unwrap();
                    self.finish(f, frames.last_mut(), ctx);
                }
                if c.goto_next_sibling() {
                    break;
                }
                if !c.goto_parent() {
                    return;
                }
            }
        }
    }
}

impl NcssCount {
    fn finish<'t>(&self, f: Frame<'t>, outer: Option<&mut Frame<'t>>, ctx: &mut Ctx) {
        let opts = &ctx.options.ncss_count;
        let (method_level, class_level) = (opts.method_report_level, opts.class_report_level);
        let kind = f.node.kind();
        let method_message = |what: &str, sig: &str, n: i64| {
            format!(
                "The {what} '{sig}' has a NCSS line count of {} (limit: {}).",
                grouped(n),
                grouped(method_level)
            )
        };
        let mut total = f.total;
        if is_type(kind) {
            let mut highest = f.highest;
            if let Some(name) = f.node.child_by_field_name("name") {
                if kind == "trigger_declaration" {
                    // The trigger's body is the method `invoke`: its own
                    // statements, the trigger itself swapped for the method.
                    let invoke = f.own;
                    highest = Some(highest.map_or(invoke, |h| h.max(invoke)));
                    // The trigger also holds `invoke` itself.
                    total += 1;
                    if invoke >= method_level {
                        ctx.report(name, method_message("method", "invoke()", invoke));
                    }
                }
                if total >= class_level {
                    // PMD's max over no methods is `(int) -Infinity`.
                    let highest = highest.unwrap_or(i64::from(i32::MIN));
                    let what = kind.trim_end_matches("_declaration");
                    let text = ctx.text(name);
                    ctx.report(
                        name,
                        format!(
                            "The {what} '{text}' has a NCSS line count of {} (limit: \
                             {class_level}, highest: {highest}).",
                            grouped(total)
                        ),
                    );
                }
            }
        } else {
            if total >= method_level {
                let (anchor, msg) = match kind {
                    "static_initializer" => (f.node, method_message("method", "<clinit>()", total)),
                    "accessor_declaration" => (
                        f.node,
                        method_message("method", &accessor_signature(f.node, ctx), total),
                    ),
                    _ => {
                        let what = if kind == "method_declaration" {
                            "method"
                        } else {
                            "constructor"
                        };
                        (
                            f.node.child_by_field_name("name").unwrap_or(f.node),
                            method_message(what, &signature(f.node, ctx), total),
                        )
                    }
                };
                ctx.report(anchor, msg);
            }
        }
        if let Some(outer) = outer {
            outer.total += total;
            if matches!(
                kind,
                "method_declaration" | "constructor_declaration" | "static_initializer"
            ) && is_type(outer.node.kind())
            {
                outer.highest = Some(outer.highest.map_or(total, |h| h.max(total)));
            }
        }
    }
}

/// `__sfdc_<property>()` for a getter, `__sfdc_<property>(<type>)` for a setter.
fn accessor_signature(acc: Node, ctx: &Ctx) -> String {
    let Some(prop) = acc.parent().and_then(|l| l.parent()) else {
        return String::new();
    };
    let pname = prop
        .child_by_field_name("declarator")
        .and_then(|d| d.child_by_field_name("name"))
        .map_or("", |p| ctx.text(p));
    let mut c = acc.walk();
    let setter = acc.children(&mut c).any(|t| t.kind() == "set");
    let param = match prop.child_by_field_name("type") {
        Some(t) if setter => type_name(t, ctx),
        _ => String::new(),
    };
    format!("__sfdc_{pname}({param})")
}

#[cfg(test)]
mod tests {
    use super::grouped;

    #[test]
    fn groups_thousands() {
        assert_eq!(grouped(7), "7");
        assert_eq!(grouped(1040), "1,040");
        assert_eq!(grouped(1234567), "1,234,567");
        assert_eq!(grouped(-1000), "-1,000");
    }
}
