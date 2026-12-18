use super::*;

pub struct AvoidGlobalInstallUninstallHandlers;
impl Rule for AvoidGlobalInstallUninstallHandlers {
    fn meta(&self) -> &'static Meta {
        &Meta {
            code: "AL003",
            name: "AvoidGlobalInstallUninstallHandlers",
            category: Category::AppExchange,
            severity: Severity::Error,
            description: "Declare installation and uninstallation handlers public instead of global.",
            kinds: &["class_declaration"],
        }
    }
    fn check(&self, n: Node, ctx: &mut Ctx) {
        if (n.child_by_field_name("interfaces").is_some_and(|i| {
            ctx.text(i).split([',', ' ', '\t', '\n', '\r']).any(|s| {
                [
                    "InstallHandler",
                    "UninstallHandler",
                    "System.InstallHandler",
                    "System.UninstallHandler",
                ]
                .iter()
                .any(|h| eq_ci(s, h))
            })
        }) && has_modifier(n, "global", ctx))
            && !test_block(n, ctx)
        {
            ctx.report(n, self.meta().description);
        }
    }
}
