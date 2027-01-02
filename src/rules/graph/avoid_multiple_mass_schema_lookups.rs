use super::*;

pub(super) struct AvoidMultipleMassSchemaLookups;

impl Rule for AvoidMultipleMassSchemaLookups {
    fn meta(&self) -> &'static Meta {
        &Meta {
            code: "GE003",
            name: "AvoidMultipleMassSchemaLookups",
            category: Category::Graph,
            severity: Severity::Error,
            description: "Reuse mass schema lookups on the same execution path.",
            kinds: &["method_declaration"],
        }
    }
    fn check(&self, node: Node, ctx: &mut Ctx) {
        calls::check(node, ctx, calls::Effect::Schema, self.meta().description);
    }
}
