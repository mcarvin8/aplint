use crate::flow::FlowCtx;
use crate::flow::subflows::Cycle;
use crate::rules::prelude::*;

pub struct CyclicSubflow;

impl Rule for CyclicSubflow {
    fn meta(&self) -> &'static Meta {
        &Meta {
            code: "AL701",
            name: "CyclicSubflow",
            category: Category::Flow,
            severity: Severity::Warning,
            description: "A subflow calls a parent flow, creating a cycle. Ensure that subflows do not call back into a parent.",
            kinds: &[],
        }
    }

    fn check_flow(&self, ctx: &mut FlowCtx) {
        for Cycle {
            line,
            column,
            element,
            target,
        } in ctx.cycles
        {
            let message =
                format!("Subflow '{element}' calls '{target}', which calls back into this flow");
            ctx.findings.push(crate::flow::FlowFinding {
                line: *line,
                column: *column,
                meta: ctx.rule,
                message,
            });
        }
    }
}
