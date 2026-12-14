use crate::rules::prelude::*;

pub struct ApexSOQLInjection;

const QUERY_METHODS: &[&str] = &[
    "query",
    "countQuery",
    "getQueryLocator",
    "queryWithBinds",
    "countQueryWithBinds",
    "getQueryLocatorWithBinds",
];

/// Types that can't carry a quote, so concatenating them is safe.
const SAFE_TYPES: &[&str] = &[
    "Id", "Integer", "Long", "Decimal", "Double", "Boolean", "Date", "Datetime", "Time",
];

const MAX_DEPTH: u8 = 4;

/// The unsafe variable concatenated into a query string, if any: a String
/// variable, parameter or record field that isn't escaped.
fn unsafe_operand<'a>(e: Node, ctx: &Ctx<'a>, depth: u8) -> Option<&'a str> {
    match e.kind() {
        "parenthesized_expression" => unsafe_operand(e.named_child(0)?, ctx, depth),
        "binary_expression" if binary_op(e, ctx) == Some("+") => {
            unsafe_operand(e.child_by_field_name("left")?, ctx, depth)
                .or_else(|| unsafe_operand(e.child_by_field_name("right")?, ctx, depth))
        }
        "identifier" => {
            let name = ctx.text(e);
            match find_var(e, name, ctx) {
                Some(v) => {
                    let ty = ctx.text(v.ty);
                    let ty = ty.strip_prefix("System.").unwrap_or(ty);
                    if v.is_final || SAFE_TYPES.iter().any(|s| eq_ci(s, ty)) {
                        return None;
                    }
                    // A local only ever assigned from escapeSingleQuotes(...) or literals is safe.
                    if !v.is_param && depth < MAX_DEPTH {
                        let mut values: Vec<Node> = v.value.into_iter().collect();
                        values.extend(assignments_to(e, name, ctx).into_iter().map(|(_, r)| r));
                        if !values.is_empty() && values.iter().all(|x| is_clean(*x, ctx, depth + 1))
                        {
                            return None;
                        }
                    }
                    Some(name)
                }
                // Unknown (e.g. inherited field): only all-caps constants are trusted.
                None if name
                    .chars()
                    .all(|c| c.is_ascii_uppercase() || c == '_' || c.is_ascii_digit()) =>
                {
                    None
                }
                None => Some(name),
            }
        }
        "field_access" => {
            let field = e.child_by_field_name("field").map(|f| ctx.text(f))?;
            // ALL_CAPS constants and `record.Id` (an Id can't contain a quote) are safe.
            let is_const = field
                .chars()
                .all(|c| c.is_ascii_uppercase() || c == '_' || c.is_ascii_digit())
                || eq_ci(field, "Id");
            let is_this = e
                .child_by_field_name("object")
                .is_some_and(|o| o.kind() == "this");
            if is_this {
                return unsafe_operand(e.child_by_field_name("field")?, ctx, depth);
            }
            (!is_const).then(|| ctx.text(e))
        }
        _ => None,
    }
}

/// True if a value assigned to a query variable can't carry injected text.
fn is_clean(e: Node, ctx: &Ctx, depth: u8) -> bool {
    match e.kind() {
        "string_literal" | "null_literal" => true,
        "method_invocation" => is_call(e, ctx, "String", &["escapeSingleQuotes"]),
        _ => unsafe_operand(e, ctx, depth).is_none() && e.kind() == "binary_expression",
    }
}

/// The unsafe input that ends up in the query string `e`, if any.
fn tainted<'a>(e: Node, ctx: &Ctx<'a>, depth: u8) -> Option<&'a str> {
    match e.kind() {
        "binary_expression" => unsafe_operand(e, ctx, depth),
        "parenthesized_expression" => tainted(e.named_child(0)?, ctx, depth),
        "identifier" if depth < MAX_DEPTH => {
            let name = ctx.text(e);
            let v = find_var(e, name, ctx)?;
            if let Some(init) = v.value {
                if let Some(t) = tainted(init, ctx, depth + 1) {
                    return Some(t);
                }
            }
            assignments_to(e, name, ctx)
                .into_iter()
                .find_map(|(compound, r)| {
                    if compound {
                        unsafe_operand(r, ctx, depth + 1)
                    } else {
                        tainted(r, ctx, depth + 1)
                    }
                })
        }
        _ => None,
    }
}

impl Rule for ApexSOQLInjection {
    fn meta(&self) -> &'static Meta {
        &Meta {
            code: "AL601",
            name: "ApexSOQLInjection",
            category: Category::Security,
            severity: Severity::Error,
            description: "Dynamic SOQL built by concatenating unescaped input allows SOQL injection. Use bind variables or String.escapeSingleQuotes.",
            kinds: &["method_invocation"],
        }
    }

    fn check(&self, node: Node, ctx: &mut Ctx) {
        if !is_call(node, ctx, "Database", QUERY_METHODS) {
            return;
        }
        let Some(q) = args(node).into_iter().next() else {
            return;
        };
        if let Some(var) = tainted(q, ctx, 0) {
            ctx.report(
                node,
                format!(
                    "Possible SOQL injection: '{var}' is concatenated into the query unescaped"
                ),
            );
        }
    }
}
