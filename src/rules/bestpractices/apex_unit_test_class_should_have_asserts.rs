use crate::rules::prelude::*;

pub struct ApexUnitTestClassShouldHaveAsserts;

/// `System.assert*`, `Assert.*` and `System.Assert.*` (the Winter '23 Assert class).
pub(crate) fn is_assert_call(n: Node, ctx: &Ctx) -> bool {
    let Some((Some(obj), name)) = call(n, ctx) else {
        return false;
    };
    (eq_ci_ws(obj, "System") && name.len() >= 6 && name[..6].eq_ignore_ascii_case("assert"))
        || eq_ci_ws(obj, "Assert")
        || eq_ci_ws(obj, "System.Assert")
}

impl Rule for ApexUnitTestClassShouldHaveAsserts {
    fn meta(&self) -> &'static Meta {
        &Meta {
            code: "AL101",
            name: "ApexUnitTestClassShouldHaveAsserts",
            category: Category::BestPractices,
            severity: Severity::Warning,
            description: "Test methods without assertions only produce coverage, not verification.",
            kinds: &["method_declaration"],
        }
    }

    fn check(&self, node: Node, ctx: &mut Ctx) {
        if !is_test_method(node, ctx) {
            return;
        }
        let Some(body) = node.child_by_field_name("body") else {
            return;
        };
        if !any_descendant(body, true, |n| is_assert_call(n, ctx)) {
            let anchor = node.child_by_field_name("name").unwrap_or(node);
            ctx.report(anchor, "Test method has no System.assert*/Assert.* call");
        }
    }
}
