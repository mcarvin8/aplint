use super::*;

pub struct AvoidUnauthorizedGetSessionIdInApex;
impl Rule for AvoidUnauthorizedGetSessionIdInApex {
    fn meta(&self) -> &'static Meta {
        &Meta {
            code: "AL012",
            name: "AvoidUnauthorizedGetSessionIdInApex",
            category: Category::AppExchange,
            severity: Severity::Warning,
            description: "Review access to the current user session ID.",
            kinds: &["method_invocation"],
        }
    }
    fn check(&self, n: Node, ctx: &mut Ctx) {
        if (is_call(n, ctx, "UserInfo", &["getSessionId"])
            || is_call(n, ctx, "System.UserInfo", &["getSessionId"]))
            && !test_block(n, ctx)
        {
            ctx.report(n, self.meta().description);
        }
    }
}
