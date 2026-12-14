use crate::rules::prelude::*;

pub struct AvoidDirectAccessTriggerMap;

impl Rule for AvoidDirectAccessTriggerMap {
    fn meta(&self) -> &'static Meta {
        &Meta {
            code: "AL403",
            name: "AvoidDirectAccessTriggerMap",
            category: Category::ErrorProne,
            severity: Severity::Error,
            description: "Trigger.new[0] ignores every other record in a bulk operation.",
            kinds: &["array_access"],
        }
    }

    fn check(&self, node: Node, ctx: &mut Ctx) {
        let Some(arr) = node.child_by_field_name("array") else {
            return;
        };
        if arr.kind() != "field_access" {
            return;
        }
        let (Some(obj), Some(field)) = (
            arr.child_by_field_name("object"),
            arr.child_by_field_name("field"),
        ) else {
            return;
        };
        let field = ctx.text(field);
        if eq_ci(ctx.text(obj), "Trigger") && (eq_ci(field, "new") || eq_ci(field, "old")) {
            ctx.report(
                node,
                format!("Avoid Trigger.{field}[i]; iterate over all records instead"),
            );
        }
    }
}
