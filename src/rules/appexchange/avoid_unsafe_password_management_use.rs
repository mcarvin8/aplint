use super::*;

pub struct AvoidUnsafePasswordManagementUse;
impl Rule for AvoidUnsafePasswordManagementUse {
    fn meta(&self) -> &'static Meta {
        &Meta {
            code: "AL013",
            name: "AvoidUnsafePasswordManagementUse",
            category: Category::AppExchange,
            severity: Severity::Error,
            description: "Check authorization before managing passwords in exposed methods.",
            kinds: &["method_invocation"],
        }
    }
    fn check(&self, n: Node, ctx: &mut Ctx) {
        if (system_call(
            n,
            ctx,
            &[
                "movePassword",
                "resetPassword",
                "resetPasswordWithEmailTemplate",
                "setPassword",
            ],
        ) && controller(n, ctx))
            && !test_block(n, ctx)
        {
            ctx.report(n, self.meta().description);
        }
    }
}
