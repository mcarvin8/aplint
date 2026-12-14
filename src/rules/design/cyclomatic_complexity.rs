use crate::rules::prelude::*;

pub struct CyclomaticComplexity;

/// PMD's default `methodReportLevel`.
const METHOD_REPORT_LEVEL: usize = 10;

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

/// Cyclomatic complexity of a method body, counted like PMD's Apex metric:
/// 1 + each if/loop/catch/ternary/`when` branch + each `&&`/`||` in their conditions.
pub(crate) fn cyclomatic(body: Node, ctx: &Ctx) -> usize {
    let mut cc = 1;
    for_each_descendant(body, true, |n| match n.kind() {
        "if_statement" | "while_statement" | "do_statement" | "for_statement"
        | "ternary_expression" => {
            cc += 1 + boolean_ops(n.child_by_field_name("condition"), ctx);
        }
        "enhanced_for_statement" | "catch_clause" => cc += 1,
        "switch_label" if n.named_child_count() > 0 => cc += 1, // `when else` has none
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
            description: "Methods with many decision points are hard to test and maintain.",
            kinds: &["method_declaration", "constructor_declaration"],
        }
    }

    fn check(&self, node: Node, ctx: &mut Ctx) {
        let Some(body) = node.child_by_field_name("body") else {
            return;
        };
        let cc = cyclomatic(body, ctx);
        if cc >= METHOD_REPORT_LEVEL {
            let name = name_of(node, ctx).unwrap_or("?");
            let anchor = node.child_by_field_name("name").unwrap_or(node);
            ctx.report(
                anchor,
                format!("The method '{name}' has a cyclomatic complexity of {cc}"),
            );
        }
    }
}
