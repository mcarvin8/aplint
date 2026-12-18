use super::*;

pub struct AvoidHardcodedCredentialsInVarAssign;
impl Rule for AvoidHardcodedCredentialsInVarAssign {
    fn meta(&self) -> &'static Meta {
        &Meta {
            code: "AL007",
            name: "AvoidHardcodedCredentialsInVarAssign",
            category: Category::AppExchange,
            severity: Severity::Warning,
            description: "Avoid assigning hardcoded credentials.",
            kinds: &["assignment_expression"],
        }
    }
    fn check(&self, n: Node, ctx: &mut Ctx) {
        report_credentials(n, ctx);
    }
}
