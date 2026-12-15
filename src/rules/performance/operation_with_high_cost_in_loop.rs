use super::operation_with_limits_in_loop::inside_loop;
use crate::rules::prelude::*;

pub struct OperationWithHighCostInLoop;

const NAMES: &[&str] = &["getGlobalDescribe", "describeSObjects"];

impl Rule for OperationWithHighCostInLoop {
    fn meta(&self) -> &'static Meta {
        &Meta {
            code: "AL505",
            name: "OperationWithHighCostInLoop",
            category: Category::Performance,
            severity: Severity::Warning,
            description: "`Schema.getGlobalDescribe()` and `Schema.describeSObjects()` are \
                          expensive; call them once outside the loop.",
            kinds: &["method_invocation"],
        }
    }

    fn check(&self, node: Node, ctx: &mut Ctx) {
        if !(is_call(node, ctx, "Schema", NAMES) || is_call(node, ctx, "System.Schema", NAMES)) {
            return;
        }
        // Like PMD: `return <operation>;` leaves the loop, so it runs once.
        let returned = node
            .parent()
            .is_some_and(|p| p.kind() == "return_statement");
        if !returned && inside_loop(node) {
            ctx.report(
                node,
                "Avoid operations in loops that may impact performances",
            );
        }
    }
}
