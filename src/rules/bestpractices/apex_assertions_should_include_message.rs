use crate::rules::prelude::*;

pub struct ApexAssertionsShouldIncludeMessage;

/// Number of arguments an assertion takes *without* its optional message.
fn required_args(obj: &str, name: &str) -> Option<usize> {
    let name = name.to_ascii_lowercase();
    if eq_ci_ws(obj, "System") {
        return match name.as_str() {
            "assert" => Some(1),
            "assertequals" | "assertnotequals" => Some(2),
            _ => None,
        };
    }
    // Like PMD, which compares full method names, `System.Assert.x` doesn't match.
    if eq_ci_ws(obj, "Assert") {
        return match name.as_str() {
            "areequal" | "arenotequal" | "isinstanceoftype" | "isnotinstanceoftype" => Some(2),
            "istrue" | "isfalse" | "isnull" | "isnotnull" => Some(1),
            "fail" => Some(0),
            _ => None,
        };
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
        // PMD only visits classes annotated @IsTest (the nearest enclosing class).
        if !enclosing(node, &["class_declaration"]).is_some_and(|c| is_test_class(c, ctx)) {
            return;
        }
        if let Some(req) = required_args(obj, name) {
            if args(node).len() == req {
                ctx.report(
                    node,
                    format!("Add a message to {obj}.{name} to explain failures"),
                );
            }
        }
    }
}
