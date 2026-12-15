use super::test_classes::for_each_test_class;
use crate::rules::prelude::*;

pub struct ApexUnitTestClassShouldHaveRunRelevantTestsAnnotation;

/// PMD only checks files whose `-meta.xml` declares at least this API version
/// (or none at all).
const MIN_API_VERSION: f64 = 66.0;

impl Rule for ApexUnitTestClassShouldHaveRunRelevantTestsAnnotation {
    fn meta(&self) -> &'static Meta {
        &Meta {
            code: "AL110",
            name: "ApexUnitTestClassShouldHaveRunRelevantTestsAnnotation",
            category: Category::BestPractices,
            severity: Severity::Info,
            description: "Test classes should declare `@IsTest(critical=true)` or \
                          `@IsTest(testFor=...)` so RunRelevantTests deployments pick them. \
                          Skipped when the class's -meta.xml API version is below 66.",
            kinds: &["parser_output"],
        }
    }

    fn check(&self, root: Node, ctx: &mut Ctx) {
        if !crate::rules::contains_ci(ctx.src, "istest") {
            return;
        }
        let mut too_old = None;
        for_each_test_class(root, ctx, &mut |class, ctx| {
            if *too_old
                .get_or_insert_with(|| ctx.api_version().is_some_and(|v| v < MIN_API_VERSION))
            {
                return;
            }
            if marks_relevant_tests(class, ctx) {
                return;
            }
            if let Some(name) = class.child_by_field_name("name") {
                ctx.report(
                    name,
                    "Apex unit test classes should have either the 'critical' or the 'testFor' \
                     modifier of the @IsTest annotation",
                );
            }
        });
    }
}

/// `@IsTest(critical=true)` or `@IsTest(testFor='...')` with a non-empty value.
fn marks_relevant_tests(class: Node, ctx: &Ctx) -> bool {
    let Some(args) =
        annotation(class, "isTest", ctx).and_then(|a| a.child_by_field_name("arguments"))
    else {
        return false;
    };
    let mut c = args.walk();
    args.named_children(&mut c).any(|kv| {
        let (Some(key), Some(value)) = (
            kv.child_by_field_name("key"),
            kv.child_by_field_name("value"),
        ) else {
            return false;
        };
        let key = ctx.text(key);
        (eq_ci(key, "critical") && eq_ci(ctx.text(value), "true"))
            || (eq_ci(key, "testFor") && string_value(value, ctx).is_some_and(|v| !v.is_empty()))
    })
}
