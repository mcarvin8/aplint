use crate::flow::{FlowCtx, name, tag};
use crate::rules::prelude::*;

pub struct PreventPassingUserDataIntoElementWithoutSharing;

impl Rule for PreventPassingUserDataIntoElementWithoutSharing {
    fn meta(&self) -> &'static Meta {
        &Meta {
            code: "AL709",
            name: "PreventPassingUserDataIntoElementWithoutSharing",
            category: Category::Flow,
            severity: Severity::Error,
            description: "User-controlled data (screen input fields, input variables) should not \
                          choose or set records in a database element of a flow running in system \
                          mode without sharing: users could reach records they can't access.",
            kinds: &[],
        }
    }

    fn check_flow(&self, ctx: &mut FlowCtx) {
        for n in ctx.taint().without_sharing.clone() {
            let el = name(n).unwrap_or("element");
            ctx.report(
                n,
                format!(
                    "User-controlled data reaches '{el}' ({}) in system mode without sharing",
                    tag(n)
                ),
            );
        }
    }
}
