use super::*;

pub struct AvoidInvalidCrudContentDistribution;
impl Rule for AvoidInvalidCrudContentDistribution {
    fn meta(&self) -> &'static Meta {
        &Meta {
            code: "AL009",
            name: "AvoidInvalidCrudContentDistribution",
            category: Category::AppExchange,
            severity: Severity::Warning,
            description: "Avoid describe-based CRUD checks on ContentDistribution.",
            kinds: &["method_invocation"],
        }
    }
    fn check(&self, n: Node, ctx: &mut Ctx) {
        if (is_call(
            n,
            ctx,
            "Schema.SObjectType.ContentDistribution",
            &[
                "isAccessible",
                "isCreateable",
                "isDeletable",
                "isUpdateable",
            ],
        )) && !test_block(n, ctx)
        {
            ctx.report(n, self.meta().description);
        }
    }
}
