use crate::rules::prelude::*;

pub struct CyclomaticComplexity;

/// PMD's default `methodReportLevel`.
const METHOD_REPORT_LEVEL: usize = 10;
/// PMD's default `classReportLevel` (sum of the class's method complexities).
const CLASS_REPORT_LEVEL: usize = 40;

/// `&&` and `||` operators in a condition.
fn boolean_ops(cond: Option<Node>, ctx: &Ctx) -> usize {
    let Some(cond) = cond else {
        return 0;
    };
    let mut n = 0;
    let mut count = |x: Node| {
        if x.kind() == "binary_expression" && matches!(binary_op(x, ctx), Some("&&" | "||")) {
            n += 1;
        }
    };
    count(cond);
    for_each_descendant(cond, true, count);
    n
}

/// Cyclomatic complexity of a method body, counted like PMD's
/// `StandardCycloVisitor`: 1, plus 1 for each if / for / while / do / ternary
/// (plus each `&&`/`||` in its condition), for-each, catch and throw, plus 1
/// for each value or type in a `when` clause (`when else` doesn't count).
pub(crate) fn cyclomatic(body: Option<Node>, ctx: &Ctx) -> usize {
    let Some(body) = body else {
        return 1;
    };
    let mut cc = 1;
    for_each_descendant(body, true, |n| match n.kind() {
        "if_statement" | "while_statement" | "do_statement" | "for_statement"
        | "ternary_expression" => {
            cc += 1 + boolean_ops(n.child_by_field_name("condition"), ctx);
        }
        "enhanced_for_statement" | "catch_clause" | "throw_statement" => cc += 1,
        "switch_label" => {
            let mut c = n.walk();
            cc += n.named_children(&mut c).filter(|x| !is_comment(*x)).count();
        }
        _ => {}
    });
    cc
}

impl Rule for CyclomaticComplexity {
    fn meta(&self) -> &'static Meta {
        &Meta {
            code: "AL303",
            name: "CyclomaticComplexity",
            category: Category::Design,
            severity: Severity::Warning,
            description: "Methods (10+) and classes (40+ in total) with many decision points are hard to test and maintain.",
            // Each class is scored in one pass (members and total together), so
            // no method body is walked twice.
            kinds: &["class_declaration", "trigger_declaration"],
        }
    }

    fn check(&self, node: Node, ctx: &mut Ctx) {
        let name = name_of(node, ctx).unwrap_or("?");
        let anchor = node.child_by_field_name("name").unwrap_or(node);
        if node.kind() == "trigger_declaration" {
            let cc = cyclomatic(node.child_by_field_name("body"), ctx);
            if cc >= METHOD_REPORT_LEVEL {
                ctx.report(
                    anchor,
                    format!("The trigger '{name}' has a cyclomatic complexity of {cc}"),
                );
            }
            return;
        }
        let Some(body) = node.child_by_field_name("body") else {
            return;
        };
        // PMD's class total sums methods, constructors and the static
        // initializer (compiled to a method), but not property accessors,
        // which are still reported on their own.
        let mut total = 0;
        let mut highest = 0;
        let mut c = body.walk();
        let members: Vec<Node> = body.named_children(&mut c).collect();
        for m in members {
            match m.kind() {
                "method_declaration" | "constructor_declaration" => {
                    let cc = cyclomatic(m.child_by_field_name("body"), ctx);
                    total += cc;
                    highest = highest.max(cc);
                    if cc >= METHOD_REPORT_LEVEL {
                        let what = if m.kind() == "constructor_declaration" {
                            "constructor"
                        } else {
                            "method"
                        };
                        let mname = name_of(m, ctx).unwrap_or("?");
                        ctx.report(
                            m.child_by_field_name("name").unwrap_or(m),
                            format!("The {what} '{mname}' has a cyclomatic complexity of {cc}"),
                        );
                    }
                }
                "static_initializer" => {
                    let cc = cyclomatic(m.named_child(0), ctx);
                    total += cc;
                    highest = highest.max(cc);
                }
                "field_declaration" => check_accessors(m, ctx),
                _ => {}
            }
        }
        if total >= CLASS_REPORT_LEVEL {
            ctx.report(
                anchor,
                format!(
                    "The class '{name}' has a total cyclomatic complexity of {total} (highest {highest})"
                ),
            );
        }
    }
}

/// Reports a property's `get { ... }` / `set { ... }` bodies that reach the
/// method level, on the accessor itself (where PMD puts it).
fn check_accessors(field: Node, ctx: &mut Ctx) {
    let mut c = field.walk();
    let Some(list) = field
        .named_children(&mut c)
        .find(|n| n.kind() == "accessor_list")
    else {
        return;
    };
    let pname = field
        .child_by_field_name("declarator")
        .and_then(|d| d.child_by_field_name("name"))
        .map_or("?", |p| ctx.text(p));
    let mut c = list.walk();
    let accessors: Vec<Node> = list.named_children(&mut c).collect();
    for acc in accessors {
        let Some(body) = acc.child_by_field_name("body") else {
            continue;
        };
        let cc = cyclomatic(Some(body), ctx);
        if cc >= METHOD_REPORT_LEVEL {
            ctx.report(
                acc,
                format!("The property accessor of '{pname}' has a cyclomatic complexity of {cc}"),
            );
        }
    }
}
