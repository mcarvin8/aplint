use super::test_classes::for_each_test_class;
use crate::rules::prelude::*;

pub struct ApexUnitTestClassShouldHaveRunAs;

impl Rule for ApexUnitTestClassShouldHaveRunAs {
    fn meta(&self) -> &'static Meta {
        &Meta {
            code: "AL109",
            name: "ApexUnitTestClassShouldHaveRunAs",
            category: Category::BestPractices,
            severity: Severity::Warning,
            description: "Test methods should run as a specific user with `System.runAs()` to \
                          check permissions.",
            kinds: &["parser_output"],
        }
    }

    fn check(&self, root: Node, ctx: &mut Ctx) {
        if !crate::rules::contains_ci(ctx.src, "istest")
            && !crate::rules::contains_ci(ctx.src, "testmethod")
        {
            return;
        }
        for_each_test_class(root, ctx, &mut |class, ctx| {
            let Some(body) = class.child_by_field_name("body") else {
                return;
            };
            let mut c = body.walk();
            for m in body.named_children(&mut c) {
                if !matches!(m.kind(), "method_declaration" | "constructor_declaration")
                    || !is_test_method(m, ctx)
                {
                    continue;
                }
                let runs_as = m
                    .child_by_field_name("body")
                    .is_some_and(|b| any_descendant(b, true, |n| n.kind() == "run_as_statement"));
                if !runs_as && let Some(name) = m.child_by_field_name("name") {
                    ctx.report(
                        name,
                        "Apex unit test classes should have at least one System.runAs() call",
                    );
                }
            }
        });
    }
}
