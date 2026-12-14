use crate::rules::prelude::*;

pub struct DebugsShouldUseLoggingLevel;

impl Rule for DebugsShouldUseLoggingLevel {
    fn meta(&self) -> &'static Meta {
        &Meta {
            code: "AL107",
            name: "DebugsShouldUseLoggingLevel",
            category: Category::BestPractices,
            severity: Severity::Info,
            description: "System.debug without a LoggingLevel logs at DEBUG and can't be filtered.",
            kinds: &["method_invocation"],
        }
    }

    fn check(&self, node: Node, ctx: &mut Ctx) {
        if is_call(node, ctx, "System", &["debug"]) && args(node).len() == 1 {
            ctx.report(
                node,
                "Pass a LoggingLevel as the first argument of System.debug",
            );
        }
    }
}
