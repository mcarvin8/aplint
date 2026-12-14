use crate::rules::prelude::*;

pub struct ApexUnitTestMethodShouldHaveIsTestAnnotation;

impl Rule for ApexUnitTestMethodShouldHaveIsTestAnnotation {
    fn meta(&self) -> &'static Meta {
        &Meta {
            code: "AL103",
            name: "ApexUnitTestMethodShouldHaveIsTestAnnotation",
            category: Category::BestPractices,
            severity: Severity::Warning,
            description: "The testMethod keyword is deprecated; use the @IsTest annotation.",
            kinds: &["method_declaration"],
        }
    }

    fn check(&self, node: Node, ctx: &mut Ctx) {
        if has_modifier(node, "testMethod", ctx) {
            let anchor = node.child_by_field_name("name").unwrap_or(node);
            ctx.report(
                anchor,
                "Use @IsTest instead of the deprecated testMethod keyword",
            );
        }
    }
}
