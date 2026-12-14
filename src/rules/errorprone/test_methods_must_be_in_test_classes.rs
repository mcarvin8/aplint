use crate::rules::prelude::*;

pub struct TestMethodsMustBeInTestClasses;

impl Rule for TestMethodsMustBeInTestClasses {
    fn meta(&self) -> &'static Meta {
        &Meta {
            code: "AL409",
            name: "TestMethodsMustBeInTestClasses",
            category: Category::ErrorProne,
            severity: Severity::Error,
            description: "Test methods outside an @IsTest class count against the org's code size limit.",
            kinds: &["method_declaration"],
        }
    }

    fn check(&self, node: Node, ctx: &mut Ctx) {
        if !is_test_method(node, ctx) {
            return;
        }
        if top_level_class(node).is_some_and(|c| !is_test_class(c, ctx)) {
            let anchor = node.child_by_field_name("name").unwrap_or(node);
            ctx.report(
                anchor,
                "Test method in a class that isn't annotated @IsTest",
            );
        }
    }
}
