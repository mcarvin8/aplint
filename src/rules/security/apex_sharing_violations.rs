use crate::rules::prelude::*;

pub struct ApexSharingViolations;

/// DML, SOQL, SOSL or any `Database.x(...)` call.
fn accesses_data(n: Node, ctx: &Ctx) -> bool {
    match n.kind() {
        "dml_expression" | "query_expression" => true,
        "method_invocation" => matches!(call(n, ctx), Some((Some(o), _)) if eq_ci(o, "Database")),
        _ => false,
    }
}

impl Rule for ApexSharingViolations {
    fn meta(&self) -> &'static Meta {
        &Meta {
            code: "AL602",
            name: "ApexSharingViolations",
            category: Category::Security,
            severity: Severity::Error,
            description: "Classes that access data (DML, SOQL, SOSL or Database methods) should declare with/without/inherited sharing explicitly.",
            kinds: &["class_declaration"],
        }
    }

    fn check(&self, node: Node, ctx: &mut Ctx) {
        // Test classes (and classes nested in them) never run in production.
        if top_level_class(node).is_some_and(|c| is_test_class(c, ctx))
            || ["with sharing", "without sharing", "inherited sharing"]
                .iter()
                .any(|m| has_modifier(node, m, ctx))
            || is_system_level(node, ctx)
        {
            return;
        }
        let Some(body) = node.child_by_field_name("body") else {
            return;
        };
        // Data access in a nested class belongs to that class.
        if any_descendant(body, true, |n| accesses_data(n, ctx)) {
            // PMD reports on the modifiers, which start with any annotation.
            ctx.report(
                node,
                "Class accesses data but declares no sharing mode; add 'with sharing' or 'inherited sharing'",
            );
        }
    }
}
