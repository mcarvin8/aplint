use crate::rules::prelude::*;

pub struct ApexSharingViolations;

impl Rule for ApexSharingViolations {
    fn meta(&self) -> &'static Meta {
        &Meta {
            code: "AL602",
            name: "ApexSharingViolations",
            category: Category::Security,
            severity: Severity::Error,
            description: "Classes doing DML should declare with/without/inherited sharing explicitly.",
            kinds: &["class_declaration"],
        }
    }

    fn check(&self, node: Node, ctx: &mut Ctx) {
        // Test classes (and classes nested in them) never run in production.
        if top_level_class(node).is_some_and(|c| is_test_class(c, ctx))
            || ["with sharing", "without sharing", "inherited sharing"]
                .iter()
                .any(|m| has_modifier(node, m, ctx))
        {
            return;
        }
        let Some(body) = node.child_by_field_name("body") else {
            return;
        };
        if contains_dml(body, ctx) {
            let anchor = node.child_by_field_name("name").unwrap_or(node);
            ctx.report(anchor, "Class performs DML but declares no sharing mode; add 'with sharing' or 'inherited sharing'");
        }
    }
}
