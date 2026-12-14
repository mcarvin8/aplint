use crate::rules::prelude::*;

pub struct AvoidLogicInTrigger;

impl Rule for AvoidLogicInTrigger {
    fn meta(&self) -> &'static Meta {
        &Meta {
            code: "AL106",
            name: "AvoidLogicInTrigger",
            category: Category::BestPractices,
            severity: Severity::Warning,
            description: "Triggers should delegate to a handler class instead of holding logic. \
                          aplint flags loops, SOQL/SOSL and DML in the trigger body; handler calls \
                          and Trigger context checks are allowed.",
            kinds: &["trigger_declaration"],
        }
    }

    fn check(&self, node: Node, ctx: &mut Ctx) {
        let Some(body) = node.child_by_field_name("body") else {
            return;
        };
        let logic = any_descendant(body, true, |n| {
            LOOPS.contains(&n.kind()) || n.kind() == "query_expression" || is_dml(n, ctx)
        });
        if logic {
            let anchor = node.child_by_field_name("name").unwrap_or(node);
            ctx.report(anchor, "Move trigger logic into a handler class");
        }
    }
}
