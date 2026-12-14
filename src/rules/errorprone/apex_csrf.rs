use crate::rules::prelude::*;

pub struct ApexCSRF;

impl Rule for ApexCSRF {
    fn meta(&self) -> &'static Meta {
        &Meta {
            code: "AL410",
            name: "ApexCSRF",
            category: Category::ErrorProne,
            severity: Severity::Error,
            description: "DML in constructors, initializers or init() runs on page load, which enables CSRF.",
            kinds: &[
                "constructor_declaration",
                "method_declaration",
                "static_initializer",
                "block",
            ],
        }
    }

    fn check(&self, node: Node, ctx: &mut Ctx) {
        let applies = match node.kind() {
            "constructor_declaration" | "static_initializer" => true,
            "method_declaration" => name_of(node, ctx).is_some_and(|n| eq_ci(n, "init")),
            // Instance initializer: a bare block directly in a class body.
            _ => node.parent().is_some_and(|p| p.kind() == "class_body"),
        };
        if !applies || top_level_class(node).is_some_and(|c| is_test_class(c, ctx)) {
            return;
        }
        if contains_dml(node, ctx) {
            let anchor = node.child_by_field_name("name").unwrap_or(node);
            ctx.report(
                anchor,
                "DML in a constructor or initializer runs on page load (CSRF risk)",
            );
        }
    }
}
