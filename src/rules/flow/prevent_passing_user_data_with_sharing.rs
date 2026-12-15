use crate::flow::FlowCtx;
use crate::rules::prelude::*;

pub struct PreventPassingUserDataIntoElementWithSharing;

impl Rule for PreventPassingUserDataIntoElementWithSharing {
    fn meta(&self) -> &'static Meta {
        &Meta {
            code: "AL708",
            name: "PreventPassingUserDataIntoElementWithSharing",
            category: Category::Flow,
            severity: Severity::Warning,
            description: "User-controlled data (screen input fields, input variables) should not \
                          choose or set records in a database element of a flow running in system \
                          mode with sharing: users could reach records they can't access.",
            kinds: &[],
        }
    }

    fn check_flow(&self, ctx: &mut FlowCtx) {
        for f in ctx.taint().with_sharing.clone() {
            let message = format!(
                "User-controlled data reaches '{}' ({}) in system mode with sharing",
                f.element, f.tag
            );
            ctx.report_at(f.line, f.column, message);
        }
    }
}
