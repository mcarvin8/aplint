use crate::flow::FlowCtx;
use crate::rules::prelude::*;

pub struct SameRecordUpdate;

impl Rule for SameRecordUpdate {
    fn meta(&self) -> &'static Meta {
        &Meta {
            code: "AL710",
            name: "SameRecordUpdate",
            category: Category::Flow,
            severity: Severity::Warning,
            description: "An after-save record-triggered flow shouldn't update the record that \
                          triggered it; set its fields in a before-save flow instead.",
            kinds: &[],
        }
    }

    fn check_flow(&self, ctx: &mut FlowCtx) {
        for f in ctx.taint().same_record.clone() {
            let message = format!(
                "'{}' updates the triggering record in an after-save flow",
                f.element
            );
            ctx.report_at(f.line, f.column, message);
        }
    }
}
