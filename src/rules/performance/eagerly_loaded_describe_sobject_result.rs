use crate::rules::prelude::*;

pub struct EagerlyLoadedDescribeSObjectResult;

const OPTION_TYPES: &[&str] = &[
    "SObjectDescribeOptions",
    "Schema.SObjectDescribeOptions",
    "FieldDescribeOptions",
    "Schema.FieldDescribeOptions",
];

/// Like PMD's `ReferenceExpression[@SObjectType]`: a dotted name with a segment
/// that is exactly `SObjectType` (`Account.SObjectType`, not `accountSObjectType`).
fn is_sobject_type_ref(n: Node, ctx: &Ctx) -> bool {
    match n.kind() {
        "identifier" => eq_ci(ctx.text(n), "SObjectType"),
        "field_access" => {
            n.child_by_field_name("field")
                .is_some_and(|f| eq_ci(ctx.text(f), "SObjectType"))
                || n.child_by_field_name("object")
                    .is_some_and(|o| is_sobject_type_ref(o, ctx))
        }
        _ => false,
    }
}

/// An argument like `SObjectDescribeOptions.DEFERRED`.
fn passes_options(node: Node, ctx: &Ctx) -> bool {
    args(node).into_iter().any(|a| {
        a.kind() == "field_access"
            && a.child_by_field_name("object").is_some_and(|o| {
                let o = ctx.text(o);
                OPTION_TYPES.iter().any(|t| eq_ci_ws(o, t))
            })
    })
}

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
        let Some((_, name)) = call(node, ctx) else {
            return;
        };
        let eager_describe = eq_ci(name, "getDescribe")
            && node
                .child_by_field_name("object")
                .is_some_and(|o| is_sobject_type_ref(o, ctx));
        let eager_bulk = eq_ci(name, "describeSObjects");
        if (eager_describe || eager_bulk) && !passes_options(node, ctx) {
            ctx.report(
                node,
                format!(
                    "Pass SObjectDescribeOptions.DEFERRED to {name} to load describe data lazily"
                ),
            );
        }
    }
}
