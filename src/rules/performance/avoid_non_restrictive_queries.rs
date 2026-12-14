use crate::rules::prelude::*;

pub struct AvoidNonRestrictiveQueries;

/// True if `soql` (upper-cased) has a WHERE or LIMIT keyword at the top level.
fn restricted(soql: &str) -> bool {
    let upper = soql.to_ascii_uppercase();
    upper
        .split(|c: char| !c.is_ascii_alphanumeric() && c != '_')
        .any(|w| w == "WHERE" || w == "LIMIT")
}

impl Rule for AvoidNonRestrictiveQueries {
    fn meta(&self) -> &'static Meta {
        &Meta {
            code: "AL504",
            name: "AvoidNonRestrictiveQueries",
            category: Category::Performance,
            severity: Severity::Warning,
            description: "Queries without WHERE or LIMIT return every row and can hit the 50,000-row limit.",
            kinds: &["query_expression", "method_invocation"],
        }
    }

    fn check(&self, node: Node, ctx: &mut Ctx) {
        if node.kind() == "query_expression" {
            // Only the outer query; parent-scoped subqueries are bounded by their parent.
            let Some(body) = node
                .named_child(0)
                .filter(|b| b.kind() == "soql_query_body")
            else {
                return;
            };
            if body.child_by_field_name("where_clause").is_none()
                && body.child_by_field_name("limit_clause").is_none()
            {
                ctx.report(node, "SOQL query has neither a WHERE nor a LIMIT clause");
            }
            return;
        }
        if is_call(node, ctx, "Database", &["query"]) {
            if let Some(q) = args(node).first().and_then(|a| string_value(*a, ctx)) {
                if q.trim_start().to_ascii_uppercase().starts_with("SELECT") && !restricted(q) {
                    ctx.report(node, "SOQL query has neither a WHERE nor a LIMIT clause");
                }
            }
        }
    }
}
