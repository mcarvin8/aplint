use super::*;

pub struct AvoidHardcodedCredentialsInVarDecls;
impl Rule for AvoidHardcodedCredentialsInVarDecls {
    fn meta(&self) -> &'static Meta {
        &Meta {
            code: "AL008",
            name: "AvoidHardcodedCredentialsInVarDecls",
            category: Category::AppExchange,
            severity: Severity::Warning,
            description: "Keep hardcoded credentials out of local variable declarations.",
            kinds: &["variable_declarator"],
        }
    }
    fn check(&self, n: Node, ctx: &mut Ctx) {
        if n.parent().is_some_and(|p| {
            p.kind() == "local_variable_declaration"
                && p.child_by_field_name("type")
                    .is_some_and(|t| eq_ci(ctx.text(t), "String"))
        }) {
            report_credentials(n, ctx);
        }
    }
}
