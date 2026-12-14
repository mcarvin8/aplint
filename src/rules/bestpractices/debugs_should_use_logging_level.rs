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
        if !is_call(node, ctx, "System", &["debug"]) {
            return;
        }
        let args = args(node);
        // Strict mode also reports `System.debug(LoggingLevel.DEBUG, ...)`.
        let debug_level = || {
            args.iter().any(|a| match a.kind() {
                "identifier" => eq_ci(ctx.text(*a), "debug"),
                "field_access" => a
                    .child_by_field_name("field")
                    .is_some_and(|f| eq_ci(ctx.text(f), "debug")),
                _ => false,
            })
        };
        if args.len() == 1
            || (ctx.options.debugs_should_use_logging_level.strict_mode
                && args.len() == 2
                && debug_level())
        {
            ctx.report(
                node,
                "Pass a LoggingLevel as the first argument of System.debug",
            );
        }
    }
}
