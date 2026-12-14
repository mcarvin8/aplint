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
            kinds: &[
                "method_declaration",
                "constructor_declaration",
                "class_declaration",
                "trigger_declaration",
                "accessor_declaration",
            ],
        }
    }

    fn check(&self, node: Node, ctx: &mut Ctx) {
        let name = name_of(node, ctx).unwrap_or("?");
        let anchor = node.child_by_field_name("name").unwrap_or(node);
        match node.kind() {
            "class_declaration" => {
                let Some(body) = node.child_by_field_name("body") else {
                    return;
                };
                // PMD sums the class's methods, constructors and static
                // initializer (compiled to a method), but not property accessors.
                let mut c = body.walk();
                let scores: Vec<usize> = body
                    .named_children(&mut c)
                    .filter_map(|m| match m.kind() {
                        "method_declaration" | "constructor_declaration" => {
                            Some(cyclomatic(m.child_by_field_name("body"), ctx))
                        }
                        "static_initializer" => Some(cyclomatic(m.named_child(0), ctx)),
                        _ => None,
                    })
                    .collect();
                let total: usize = scores.iter().sum();
                if total >= CLASS_REPORT_LEVEL {
                    let highest = scores.iter().max().copied().unwrap_or(0);
                    ctx.report(
                        anchor,
                        format!(
                            "The class '{name}' has a total cyclomatic complexity of {total} (highest {highest})"
                        ),
                    );
                }
            }
            "accessor_declaration" => {
                let Some(body) = node.child_by_field_name("body") else {
                    return;
                };
                let cc = cyclomatic(Some(body), ctx);
                if cc >= METHOD_REPORT_LEVEL {
                    // Report on the accessor (`get {`), which is where PMD puts it.
                    let field = enclosing(node, &["field_declaration"]);
                    let prop = field
                        .and_then(|f| f.child_by_field_name("declarator"))
                        .and_then(|d| d.child_by_field_name("name"));
                    let pname = prop.map_or("?", |p| ctx.text(p));
                    ctx.report(
                        node,
                        format!(
                            "The property accessor of '{pname}' has a cyclomatic complexity of {cc}"
                        ),
                    );
                }
            }
            kind => {
                let cc = cyclomatic(node.child_by_field_name("body"), ctx);
                if cc >= METHOD_REPORT_LEVEL {
                    let what = match kind {
                        "trigger_declaration" => "trigger",
                        "constructor_declaration" => "constructor",
                        _ => "method",
                    };
                    ctx.report(
                        anchor,
                        format!("The {what} '{name}' has a cyclomatic complexity of {cc}"),
                    );
                }
            }
        }
    }
}
