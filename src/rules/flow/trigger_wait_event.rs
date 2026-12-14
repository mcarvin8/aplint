use crate::flow::{FlowCtx, children, name};
use crate::rules::prelude::*;

pub struct TriggerWaitEvent;

impl Rule for TriggerWaitEvent {
    fn meta(&self) -> &'static Meta {
        &Meta {
            code: "AL713",
            name: "TriggerWaitEvent",
            category: Category::Flow,
            severity: Severity::Error,
            description: "Triggered flows can't contain wait elements; use a scheduled path for async work.",
            kinds: &[],
        }
    }

    fn check_flow(&self, ctx: &mut FlowCtx) {
        let flow = ctx.flow;
        if !super::is_triggered(flow) {
            return;
        }
        for w in children(flow.root(), "waits") {
            let n = name(w).unwrap_or("wait");
            ctx.report(w, format!("Wait '{n}' in a triggered flow"));
        }
    }
}
