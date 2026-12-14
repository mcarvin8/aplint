use crate::flow::crawl::start_element;
use crate::flow::{FlowCtx, children, descendants, name, tag};
use crate::rules::prelude::*;

pub struct TriggerCallout;

impl Rule for TriggerCallout {
    fn meta(&self) -> &'static Meta {
        &Meta {
            code: "AL711",
            name: "TriggerCallout",
            category: Category::Flow,
            severity: Severity::Error,
            description: "Callouts in a triggered flow belong on an asynchronous scheduled path, not the synchronous path.",
            kinds: &[],
        }
    }

    fn check_flow(&self, ctx: &mut FlowCtx) {
        let flow = ctx.flow;
        if !super::is_triggered(flow) {
            return;
        }
        let Some(start) = start_element(flow) else {
            return;
        };
        let Some(graph) = ctx.graph() else { return };
        let has_scheduled_path =
            descendants(start, "scheduledPaths").any(|p| children(p, "connector").next().is_some());
        // Names of the elements on the synchronous path.
        let sync: std::collections::HashSet<Option<&str>> = if has_scheduled_path {
            // The synchronous path starts at the start element's own
            // connector; scheduled paths are asynchronous.
            let Some(conn) = children(start, "connector").next() else {
                return;
            };
            let mut target = children(conn, "targetReference");
            let target = match (target.next(), target.next()) {
                (Some(t), None) => t.text().filter(|t| !t.is_empty()),
                _ => None,
            };
            let Some(target) = target else { return };
            if graph.get(Some(target)).is_none() {
                return;
            }
            graph.descendants_of(target)
        } else {
            graph.reached().into_iter().map(|(n, _)| n).collect()
        };
        let callouts: Vec<_> = children(flow.root(), "actionCalls")
            .filter(|a| {
                let mut t = children(*a, "actionType");
                matches!((t.next(), t.next()), (Some(t), None) if t.text() == Some("externalService"))
            })
            .filter(|a| sync.contains(&name(*a)))
            .collect();
        for a in callouts {
            let n = name(a).unwrap_or(tag(a));
            ctx.report(
                a,
                format!("Callout '{n}' on the synchronous path of a triggered flow"),
            );
        }
    }
}
