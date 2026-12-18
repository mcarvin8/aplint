use super::*;

pub struct AvoidUnauthorizedApiSessionIdInApex;
impl Rule for AvoidUnauthorizedApiSessionIdInApex {
    fn meta(&self) -> &'static Meta {
        &Meta {
            code: "AL011",
            name: "AvoidUnauthorizedApiSessionIdInApex",
            category: Category::AppExchange,
            severity: Severity::Warning,
            description: "Review exposure of session IDs through API merge fields.",
            kinds: &["string_literal"],
        }
    }
    fn check(&self, n: Node, ctx: &mut Ctx) {
        if (contains_ci(ctx.text(n), "{!API.Session_ID}")) && !test_block(n, ctx) {
            ctx.report(n, self.meta().description);
        }
    }
}
