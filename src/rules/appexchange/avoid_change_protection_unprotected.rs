use super::*;

pub struct AvoidChangeProtectionUnprotected;
impl Rule for AvoidChangeProtectionUnprotected {
    fn meta(&self) -> &'static Meta {
        &Meta {
            code: "AL001",
            name: "AvoidChangeProtectionUnprotected",
            category: Category::AppExchange,
            severity: Severity::Error,
            description: "Restrict changes to unprotected features in exposed methods.",
            kinds: &["method_invocation"],
        }
    }
    fn check(&self, n: Node, ctx: &mut Ctx) {
        if ((is_call(n, ctx, "FeatureManagement", &["changeProtection"])
            || is_call(n, ctx, "System.FeatureManagement", &["changeProtection"]))
            && controller(n, ctx)
            && matches!(args(n).as_slice(),[_,_,last] if string_value(*last,ctx).is_some_and(|s|eq_ci(s,"Unprotected"))))
            && !test_block(n, ctx)
        {
            ctx.report(n, self.meta().description);
        }
    }
}
