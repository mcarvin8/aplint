use crate::rules::prelude::*;

pub struct ApexSuggestUsingNamedCred;

impl Rule for ApexSuggestUsingNamedCred {
    fn meta(&self) -> &'static Meta {
        &Meta {
            code: "AL604",
            name: "ApexSuggestUsingNamedCred",
            category: Category::Security,
            severity: Severity::Warning,
            description: "Building Authorization headers in code exposes credentials. Use Named Credentials.",
            kinds: &["method_invocation"],
        }
    }

    fn check(&self, node: Node, ctx: &mut Ctx) {
        let Some((_, name)) = call(node, ctx) else {
            return;
        };
        if !eq_ci(name, "setHeader") {
            return;
        }
        let a = args(node);
        let is_auth = a
            .first()
            .and_then(|k| literal_prefix(*k, ctx, 0))
            .is_some_and(|k| eq_ci(k, "Authorization"));
        // `{!$Credential.*}` merge fields are the Named Credential way of doing this.
        let uses_merge_field = a
            .get(1)
            .and_then(|v| literal_prefix(*v, ctx, 0))
            .is_some_and(|v| v.contains("{!$Credential"));
        if is_auth && !uses_merge_field {
            ctx.report(
                node,
                "Authorization header set in code; use a Named Credential instead",
            );
        }
    }
}
