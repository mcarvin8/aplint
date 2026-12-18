use super::*;

pub struct AvoidSecurityEnforcedOldApiVersion;
impl Rule for AvoidSecurityEnforcedOldApiVersion {
    fn meta(&self) -> &'static Meta {
        &Meta {
            code: "AL010",
            name: "AvoidSecurityEnforcedOldApiVersion",
            category: Category::AppExchange,
            severity: Severity::Warning,
            description: "WITH SECURITY_ENFORCED requires API version 48 or later.",
            kinds: &["query_expression"],
        }
    }
    fn check(&self, n: Node, ctx: &mut Ctx) {
        if (contains_ci(ctx.text(n), "SECURITY_ENFORCED")
            && ctx
                .text(n)
                .split_whitespace()
                .zip(ctx.text(n).split_whitespace().skip(1))
                .any(|(a, b)| {
                    eq_ci(a, "with") && eq_ci(b.trim_end_matches(']'), "security_enforced")
                })
            && ctx.api_version().is_some_and(|v| v < 48.0))
            && !test_block(n, ctx)
        {
            ctx.report(n, self.meta().description);
        }
    }
}
