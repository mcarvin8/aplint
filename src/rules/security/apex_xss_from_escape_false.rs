//! A port of PMD's ApexXSSFromEscapeFalseRule: in a class that is not a test
//! or system-level class, an `addError(x, false)` call reports every
//! variable it reads (`false` turns off HTML escaping of the message).

use super::pmd_ast::{is_var, skipped_class, unparen};
use crate::rules::prelude::*;

pub struct ApexXSSFromEscapeFalse;

impl Rule for ApexXSSFromEscapeFalse {
    fn meta(&self) -> &'static Meta {
        &Meta {
            code: "AL608",
            name: "ApexXSSFromEscapeFalse",
            category: Category::Security,
            severity: Severity::Error,
            description: "addError(message, false) doesn't escape the message: variables in it can carry HTML or script into the page.",
            kinds: &["class_declaration"],
        }
    }

    fn check(&self, class: Node, ctx: &mut Ctx) {
        if !crate::rules::contains_ci(ctx.src, "adderror") {
            return;
        }
        if skipped_class(class, ctx) {
            return;
        }
        let Some(body) = class.child_by_field_name("body") else {
            return;
        };
        let mut calls = Vec::new();
        for_each_descendant(body, true, |n| {
            if n.kind() == "method_invocation"
                && n.child_by_field_name("name")
                    .is_some_and(|m| eq_ci(ctx.text(m), "addError"))
            {
                calls.push(n);
            }
        });
        for call in calls {
            let a = args(call);
            let escape_off = a.len() == 2 && {
                let flag = unparen(a[1]);
                flag.kind() == "boolean" && !eq_ci(ctx.text(flag), "true")
            };
            if !escape_off {
                continue;
            }
            let mut vars = Vec::new();
            variables(call, ctx, &mut vars);
            for v in vars {
                ctx.report(v, "Apex classes should escape Strings in error messages");
            }
        }
    }
}

/// True if `n` is a name or a chain of names (PMD's `ReferenceExpression`).
fn is_reference(n: Node) -> bool {
    match n.kind() {
        "identifier" => true,
        "field_access" => n.child_by_field_name("object").is_some_and(is_reference),
        _ => false,
    }
}

/// The `VariableExpression`s PMD finds below `n`, in source order.
fn variables<'t>(n: Node<'t>, ctx: &Ctx, out: &mut Vec<Node<'t>>) {
    match n.kind() {
        "method_invocation" => {
            // A receiver made of names is a `ReferenceExpression`, not a variable.
            if let Some(r) = n.child_by_field_name("object").map(unparen)
                && !is_reference(r)
            {
                variables(r, ctx, out);
            }
            for a in args(n) {
                variables(a, ctx, out);
            }
        }
        "identifier" => out.push(n),
        "field_access" => {
            if is_var(n, ctx) {
                out.push(n);
            }
            if let Some(o) = n.child_by_field_name("object").map(unparen)
                && !is_reference(o)
            {
                variables(o, ctx, out);
            }
        }
        // Field names in queries are not variables.
        "query_expression" | "soql_query_body" | "sosl_query_body" => {}
        _ => {
            let mut c = n.walk();
            for child in n.named_children(&mut c) {
                if child.kind() != "type_identifier" && !child.kind().ends_with("_type") {
                    variables(child, ctx, out);
                }
            }
        }
    }
}
