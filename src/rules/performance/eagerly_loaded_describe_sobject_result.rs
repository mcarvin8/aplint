use crate::rules::prelude::*;

pub struct EagerlyLoadedDescribeSObjectResult;

impl Rule for EagerlyLoadedDescribeSObjectResult {
    fn meta(&self) -> &'static Meta {
        &Meta {
            code: "AL503",
            name: "EagerlyLoadedDescribeSObjectResult",
            category: Category::Performance,
            severity: Severity::Warning,
            description: "Describe calls without SObjectDescribeOptions.DEFERRED load every field and child relationship up front.",
            kinds: &["method_invocation"],
        }
    }

    fn check(&self, node: Node, ctx: &mut Ctx) {
        let Some((Some(obj), name)) = call(node, ctx) else {
            return;
        };
        let n_args = args(node).len();
        let eager_describe = eq_ci(name, "getDescribe")
            && n_args == 0
            && obj.to_ascii_lowercase().ends_with("sobjecttype");
        let eager_bulk = eq_ci(name, "describeSObjects") && eq_ci_ws(obj, "Schema") && n_args == 1;
        if eager_describe || eager_bulk {
            ctx.report(
                node,
                format!(
                    "Pass SObjectDescribeOptions.DEFERRED to {name} to load describe data lazily"
                ),
            );
        }
    }
}
