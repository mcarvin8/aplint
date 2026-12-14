use crate::flow::{FlowCtx, name, tag};
use crate::rules::prelude::*;

pub struct UnreachableElement;

impl Rule for UnreachableElement {
    fn meta(&self) -> &'static Meta {
        &Meta {
            code: "AL714",
            name: "UnreachableElement",
            category: Category::Flow,
            severity: Severity::Info,
            description: "Elements not connected to the start element never run; connect or remove them.",
            kinds: &[],
        }
    }

    fn check_flow(&self, ctx: &mut FlowCtx) {
        let Some(graph) = ctx.graph() else { return };
        let reached = graph.reached();
        let found: Vec<_> = graph
            .traversable()
            .filter_map(|el| {
                let n = name(el)?;
                if reached.contains(&(Some(n), tag(el))) {
                    return None;
                }
                // Reported where Flow Scanner finds the name.
                graph.get(Some(n)).map(|at| (at, n))
            })
            .collect();
        for (at, n) in found {
            ctx.report(at, format!("'{n}' can't be reached from the start element"));
        }
    }
}
