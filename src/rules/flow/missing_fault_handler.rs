use crate::flow::{FlowCtx, child, name, tag};
use crate::rules::prelude::*;

pub struct MissingFaultHandler;

/// Elements that can fail and take a fault connector.
const FALLIBLE: &[&str] = &[
    "recordCreates",
    "recordUpdates",
    "recordDeletes",
    "actionCalls",
    "subflows",
];

impl Rule for MissingFaultHandler {
    fn meta(&self) -> &'static Meta {
        &Meta {
            code: "AL706",
            name: "MissingFaultHandler",
            category: Category::Flow,
            severity: Severity::Error,
            description: "Elements that can fail should have a fault connector to handle the error.",
            kinds: &[],
        }
    }

    fn check_flow(&self, ctx: &mut FlowCtx) {
        let flow = ctx.flow;
        for el in flow
            .root()
            .children()
            .filter(|n| FALLIBLE.contains(&tag(*n)))
        {
            if child(el, "faultConnector").is_none() {
                let what = name(el).unwrap_or(tag(el));
                ctx.report(el, format!("'{what}' ({}) has no fault connector", tag(el)));
            }
        }
    }
}
