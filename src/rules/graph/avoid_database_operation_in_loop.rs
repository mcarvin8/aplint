use super::*;

pub(super) struct AvoidDatabaseOperationInLoop;

impl Rule for AvoidDatabaseOperationInLoop {
    fn meta(&self) -> &'static Meta {
        &Meta {
            code: "GE002",
            name: "AvoidDatabaseOperationInLoop",
            category: Category::Graph,
            severity: Severity::Error,
            description: "Move database operations out of loops and bulkify the work.",
            kinds: &["method_declaration"],
        }
    }
    fn check(&self, node: Node, ctx: &mut Ctx) {
        calls::check(node, ctx, calls::Effect::Database, self.meta().description);
    }
}
