use crate::flow::{FlowCtx, children, descendants, name};
use crate::rules::prelude::*;

pub struct MissingNextValueConnector;

impl Rule for MissingNextValueConnector {
    fn meta(&self) -> &'static Meta {
        &Meta {
            code: "AL707",
            name: "MissingNextValueConnector",
            category: Category::Flow,
            severity: Severity::Error,
            description: "A loop needs a 'For Each Item' (next value) connector, or it never iterates.",
            kinds: &[],
        }
    }

    fn check_flow(&self, ctx: &mut FlowCtx) {
        let flow = ctx.flow;
        for l in children(flow.root(), "loops") {
            if descendants(l, "nextValueConnector").next().is_none() {
                let what = name(l).unwrap_or("loop");
                ctx.report(l, format!("Loop '{what}' has no next value connector"));
            }
        }
    }
}
