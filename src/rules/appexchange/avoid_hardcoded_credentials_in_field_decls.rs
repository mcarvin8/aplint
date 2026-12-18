use super::*;

pub struct AvoidHardcodedCredentialsInFieldDecls;
impl Rule for AvoidHardcodedCredentialsInFieldDecls {
    fn meta(&self) -> &'static Meta {
        &Meta {
            code: "AL004",
            name: "AvoidHardcodedCredentialsInFieldDecls",
            category: Category::AppExchange,
            severity: Severity::Warning,
            description: "Keep hardcoded credentials out of field declarations.",
            kinds: &["variable_declarator"],
        }
    }
    fn check(&self, n: Node, ctx: &mut Ctx) {
        if n.parent().is_some_and(|p| p.kind() == "field_declaration") {
            report_credentials(n, ctx);
        }
    }
}
