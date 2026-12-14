use crate::rules::prelude::*;

pub struct ApexUnitTestShouldNotUseSeeAllDataTrue;

impl Rule for ApexUnitTestShouldNotUseSeeAllDataTrue {
    fn meta(&self) -> &'static Meta {
        &Meta {
            code: "AL104",
            name: "ApexUnitTestShouldNotUseSeeAllDataTrue",
            category: Category::BestPractices,
            severity: Severity::Warning,
            description: "Tests that see org data are brittle; create test data instead.",
            kinds: &["annotation"],
        }
    }

    fn check(&self, node: Node, ctx: &mut Ctx) {
        if !name_of(node, ctx).is_some_and(|n| eq_ci(n, "isTest")) {
            return;
        }
        let see_all = any_descendant(node, false, |kv| {
            kv.kind() == "annotation_key_value"
                && kv
                    .child_by_field_name("key")
                    .is_some_and(|k| eq_ci(ctx.text(k), "SeeAllData"))
                && kv
                    .child_by_field_name("value")
                    .is_some_and(|v| eq_ci(ctx.text(v), "true"))
        });
        if see_all {
            ctx.report(
                node,
                "Avoid @IsTest(SeeAllData=true); create test data instead",
            );
        }
    }
}
