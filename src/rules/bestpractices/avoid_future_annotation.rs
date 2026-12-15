use crate::rules::prelude::*;

pub struct AvoidFutureAnnotation;

impl Rule for AvoidFutureAnnotation {
    fn meta(&self) -> &'static Meta {
        &Meta {
            code: "AL111",
            name: "AvoidFutureAnnotation",
            category: Category::BestPractices,
            severity: Severity::Info,
            description: "`@Future` methods are limited; a Queueable class does the same job \
                          with more control.",
            kinds: &["annotation"],
        }
    }

    fn check(&self, node: Node, ctx: &mut Ctx) {
        if !node
            .child_by_field_name("name")
            .is_some_and(|n| eq_ci(ctx.text(n), "future"))
        {
            return;
        }
        let on_method = node
            .parent()
            .and_then(|m| m.parent())
            .is_some_and(|d| matches!(d.kind(), "method_declaration" | "constructor_declaration"));
        if on_method {
            ctx.report(
                node,
                "Usage of @Future annotation should be limited. Consider implementing the \
                 Queueable interface instead.",
            );
        }
    }
}
