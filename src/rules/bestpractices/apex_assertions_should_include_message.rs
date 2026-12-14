use crate::rules::prelude::*;

pub struct ApexAssertionsShouldIncludeMessage;

/// Number of arguments an assertion takes *without* its optional message.
fn required_args(obj: &str, name: &str) -> Option<usize> {
    let is = |names: &[&str]| names.iter().any(|n| eq_ci(name, n));
    if eq_ci_ws(obj, "System") {
        if eq_ci(name, "assert") {
            return Some(1);
        }
        if is(&["assertEquals", "assertNotEquals"]) {
            return Some(2);
        }
        return None;
    }
    // PMD compares the written name, so it misses `System.Assert.x`; we don't.
    if eq_ci_ws(obj, "Assert") || eq_ci_ws(obj, "System.Assert") {
        if is(&[
            "areEqual",
            "areNotEqual",
            "isInstanceOfType",
            "isNotInstanceOfType",
        ]) {
            return Some(2);
        }
        if is(&["isTrue", "isFalse", "isNull", "isNotNull"]) {
            return Some(1);
        }
        if eq_ci(name, "fail") {
            return Some(0);
        }
    }
    None
}

impl Rule for ApexAssertionsShouldIncludeMessage {
    fn meta(&self) -> &'static Meta {
        &Meta {
            code: "AL102",
            name: "ApexAssertionsShouldIncludeMessage",
            category: Category::BestPractices,
            severity: Severity::Info,
            description: "Assertions without a message make failing tests harder to diagnose. Checked in @IsTest classes only, as in PMD.",
            kinds: &["method_invocation"],
        }
    }

    fn check(&self, node: Node, ctx: &mut Ctx) {
        let Some((Some(obj), name)) = call(node, ctx) else {
            return;
        };
        // Cheap name check first; the class lookup walks up the tree.
        let Some(req) = required_args(obj, name) else {
            return;
        };
        // PMD only visits classes annotated @IsTest (the nearest enclosing class).
        if !enclosing(node, &["class_declaration"]).is_some_and(|c| is_test_class(c, ctx)) {
            return;
        }
        if args(node).len() == req {
            ctx.report(
                node,
                format!("Add a message to {obj}.{name} to explain failures"),
            );
        }
    }
}
