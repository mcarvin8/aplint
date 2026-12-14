use crate::rules::prelude::*;

pub struct AvoidDebugStatements;

impl Rule for AvoidDebugStatements {
    fn meta(&self) -> &'static Meta {
        &Meta {
            code: "AL502",
            name: "AvoidDebugStatements",
            category: Category::Performance,
            severity: Severity::Info,
            description: "System.debug calls cost CPU time even when debug logs are off.",
            kinds: &["method_invocation"],
        }
    }

    fn check(&self, node: Node, ctx: &mut Ctx) {
        if is_call(node, ctx, "System", &["debug"]) {
            ctx.report(node, "Avoid System.debug in production code");
        }
    }
}
