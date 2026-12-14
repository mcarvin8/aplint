use crate::flow::{FlowCtx, child, name, named_elements, tag};
use crate::rules::prelude::*;

pub struct MissingDescription;

impl Rule for MissingDescription {
    fn meta(&self) -> &'static Meta {
        &Meta {
            code: "AL705",
            name: "MissingDescription",
            category: Category::Flow,
            severity: Severity::Info,
            description: "Flows and their elements should have descriptions, so others can maintain them.",
            kinds: &[],
        }
    }

    fn check_flow(&self, ctx: &mut FlowCtx) {
        let flow = ctx.flow;
        if child(flow.root(), "description").is_none() {
            // Flow Scanner reports the flow itself on line 2, where the
            // <Flow> element usually starts.
            ctx.report_at_line(2, "The flow has no description");
        }
        for el in named_elements(flow) {
            if tag(el) != "rules" && child(el, "description").is_none() {
                let n = name(el).unwrap_or_default();
                ctx.report(el, format!("'{n}' ({}) has no description", tag(el)));
            }
        }
    }
}
