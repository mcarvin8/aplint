use crate::flow::{FlowCtx, child, children};
use crate::rules::prelude::*;

pub struct TriggerEntryCriteria;

impl Rule for TriggerEntryCriteria {
    fn meta(&self) -> &'static Meta {
        &Meta {
            code: "AL712",
            name: "TriggerEntryCriteria",
            category: Category::Flow,
            severity: Severity::Error,
            description: "Record-triggered flows should have entry criteria, so they don't run on every save.",
            kinds: &[],
        }
    }

    fn check_flow(&self, ctx: &mut FlowCtx) {
        let flow = ctx.flow;
        let mut starts = children(flow.root(), "start");
        let (Some(start), None) = (starts.next(), starts.next()) else {
            return;
        };
        if children(start, "recordTriggerType").count() != 1 {
            return;
        }
        if child(start, "filters").is_none() && child(start, "filterFormula").is_none() {
            ctx.report(start, "Record-triggered flow has no entry criteria");
        }
    }
}
