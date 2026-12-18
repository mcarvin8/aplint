use super::*;

pub struct AvoidHardcodedCredentialsInSetPassword;
impl Rule for AvoidHardcodedCredentialsInSetPassword {
    fn meta(&self) -> &'static Meta {
        &Meta {
            code: "AL006",
            name: "AvoidHardcodedCredentialsInSetPassword",
            category: Category::AppExchange,
            severity: Severity::Error,
            description: "Avoid passing a hardcoded password to setPassword.",
            kinds: &["method_invocation"],
        }
    }
    fn check(&self, n: Node, ctx: &mut Ctx) {
        if !system_call(n, ctx, &["setPassword"]) {
            return;
        }
        if let Some(value) = args(n).last() {
            let hardcoded = |v: Node| v.kind() == "string_literal";
            if (hardcoded(*value) || any_descendant(*value, false, hardcoded))
                && !test_block(n, ctx)
            {
                ctx.report(n, self.meta().description);
            }
        }
    }
}
