use crate::rules::prelude::*;

pub struct AvoidGlobalModifier;

impl Rule for AvoidGlobalModifier {
    fn meta(&self) -> &'static Meta {
        &Meta {
            code: "AL105",
            name: "AvoidGlobalModifier",
            category: Category::BestPractices,
            severity: Severity::Warning,
            description: "Global types can never be removed from a managed package; prefer public.",
            kinds: &["class_declaration", "interface_declaration"],
        }
    }

    fn check(&self, node: Node, ctx: &mut Ctx) {
        // Like PMD, only the top-level type is checked: a global member needs a
        // global outer type, so reporting that one is enough.
        if node.parent().is_some_and(|p| p.kind() != "parser_output")
            || !has_modifier(node, "global", ctx)
            || annotation(node, "RestResource", ctx).is_some()
        {
            return;
        }
        // Like PMD, classes exposing webservice methods need `global`.
        let has_webservice = node.child_by_field_name("body").is_some_and(|b| {
            let mut c = b.walk();
            b.named_children(&mut c)
                .any(|m| m.kind() == "method_declaration" && has_modifier(m, "webservice", ctx))
        });
        if !has_webservice {
            let anchor = node.child_by_field_name("name").unwrap_or(node);
            ctx.report(
                anchor,
                "Avoid the global modifier; use public unless it must be global",
            );
        }
    }
}
