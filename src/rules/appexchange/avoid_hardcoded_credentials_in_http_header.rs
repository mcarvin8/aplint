use super::*;

pub struct AvoidHardcodedCredentialsInHttpHeader;
impl Rule for AvoidHardcodedCredentialsInHttpHeader {
    fn meta(&self) -> &'static Meta {
        &Meta {
            code: "AL005",
            name: "AvoidHardcodedCredentialsInHttpHeader",
            category: Category::AppExchange,
            severity: Severity::Warning,
            description: "Use a named credential for authentication headers.",
            kinds: &["method_invocation"],
        }
    }
    fn check(&self, n: Node, ctx: &mut Ctx) {
        if !name_of(n, ctx).is_some_and(|m| eq_ci(m, "setHeader")) {
            return;
        }
        let arguments = args(n);
        let [key, value] = arguments.as_slice() else {
            return;
        };
        if secret_name(ctx.text(*key))
            && (literal(*value, ctx) || any_descendant(*value, false, |v| literal(v, ctx)))
            && !test_block(n, ctx)
        {
            ctx.report(n, self.meta().description);
        }
    }
}
