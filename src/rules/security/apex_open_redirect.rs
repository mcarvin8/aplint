//! A port of PMD's ApexOpenRedirectRule. In a class that is not a test or
//! system-level class, `new PageReference(x)` is reported when `x` (or the
//! leftmost operand of a concatenation) is a variable not known to start
//! with a literal. Like PMD, a variable is known safe, by name and for the
//! whole class, when it is declared with a literal or a concatenation that
//! starts with one, assigned such a concatenation (not a plain literal), or
//! is a `String` field initialized with a literal.

use std::collections::HashSet;

use super::pmd_ast::{Key, children, is_binary, is_literal, is_var, key, skipped_class};
use crate::rules::prelude::*;

pub struct ApexOpenRedirect;

impl Rule for ApexOpenRedirect {
    fn meta(&self) -> &'static Meta {
        &Meta {
            code: "AL609",
            name: "ApexOpenRedirect",
            category: Category::Security,
            severity: Severity::Error,
            description: "A PageReference built from a variable can redirect users to an attacker's site; redirect to a known location.",
            kinds: &["class_declaration"],
        }
    }

    fn check(&self, class: Node, ctx: &mut Ctx) {
        if !crate::rules::contains_ci(ctx.src, "pagereference") || skipped_class(class, ctx) {
            return;
        }
        let Some(body) = class.child_by_field_name("body") else {
            return;
        };
        let id = class.id();
        let (mut assigns, mut decls, mut news) = (Vec::new(), Vec::new(), Vec::new());
        let mut safe: HashSet<Key> = HashSet::new();
        for_each_descendant(body, true, |n| match n.kind() {
            "assignment_expression" => assigns.push(n),
            "variable_declarator" => {
                let decl = n.parent();
                if decl.is_some_and(|d| d.kind() == "field_declaration") {
                    // PMD's `ASTField`: a String field with a literal value.
                    let string = decl
                        .and_then(|d| d.child_by_field_name("type"))
                        .is_some_and(|t| eq_ci(ctx.text(t), "String"));
                    if string
                        && n.child_by_field_name("value").is_some_and(is_literal)
                        && let Some(name) = n.child_by_field_name("name")
                    {
                        safe.insert((id, "", ctx.text(name)));
                    }
                } else {
                    decls.push(n);
                }
            }
            "object_creation_expression" => news.push(n),
            _ => {}
        });
        for n in assigns.into_iter().chain(decls) {
            find_safe(n, n, id, ctx, &mut safe);
        }
        for n in news {
            let page_ref = n
                .child_by_field_name("type")
                .is_some_and(|t| eq_ci(ctx.text(t), "PageReference"));
            let in_test = enclosing(n, &["method_declaration", "constructor_declaration"])
                .is_some_and(|m| is_test_method(m, ctx));
            if page_ref && !in_test {
                report_unsafe(n, id, &safe, ctx);
            }
        }
    }
}

/// PMD's `findSafeLiterals`: `origin` is the declaration or assignment that
/// `n` (itself, or a concatenation in it) belongs to.
fn find_safe<'a>(n: Node, origin: Node, id: usize, ctx: &Ctx<'a, '_>, safe: &mut HashSet<Key<'a>>) {
    let kids = children(n);
    if let Some(&b) = kids.iter().find(|c| is_binary(**c, ctx)) {
        find_safe(b, origin, id, ctx, safe);
    }
    // A literal first: `x = 'lit'` doesn't count (the target comes first).
    if !kids.first().is_some_and(|c| is_literal(*c)) {
        return;
    }
    let target = match (n.kind(), origin.kind()) {
        ("variable_declarator", _) | ("binary_expression", "variable_declarator") => {
            origin.child_by_field_name("name")
        }
        ("binary_expression", "assignment_expression") => {
            children(origin).into_iter().find(|c| is_var(*c, ctx))
        }
        _ => None,
    };
    if let Some(k) = target.and_then(|t| key(id, t, ctx)) {
        safe.insert(k);
    }
}

/// PMD's `getObjectValue`: a variable as the first argument or the left
/// operand, recursively through concatenations.
fn report_unsafe(n: Node, id: usize, safe: &HashSet<Key>, ctx: &mut Ctx) {
    let kids = children(n);
    if let Some(&first) = kids.first()
        && is_var(first, ctx)
        && key(id, first, ctx).is_some_and(|k| !safe.contains(&k))
    {
        ctx.report(
            first,
            "Apex classes should safely redirect to a known location",
        );
    }
    for k in kids {
        if is_binary(k, ctx) {
            report_unsafe(k, id, safe, ctx);
        }
    }
}
