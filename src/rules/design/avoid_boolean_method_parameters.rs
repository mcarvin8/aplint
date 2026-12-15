use crate::rules::prelude::*;

pub struct AvoidBooleanMethodParameters;

const MESSAGE: &str = "Avoid Boolean method parameters";

impl Rule for AvoidBooleanMethodParameters {
    fn meta(&self) -> &'static Meta {
        &Meta {
            code: "AL306",
            name: "AvoidBooleanMethodParameters",
            category: Category::Design,
            severity: Severity::Info,
            description: "A Boolean parameter of a public or global method usually means the \
                          method does two things; split it instead.",
            kinds: &[
                "method_declaration",
                "constructor_declaration",
                "interface_body",
                "field_declaration",
            ],
        }
    }

    fn check(&self, node: Node, ctx: &mut Ctx) {
        match node.kind() {
            // Interface methods are implicitly public (and take no modifiers).
            "interface_body" => {
                let mut c = node.walk();
                for m in node.named_children(&mut c) {
                    if m.kind() == "method_declaration" && !is_public_or_global(m, ctx) {
                        check_params(m, ctx);
                    }
                }
            }
            "field_declaration" => check_setters(node, ctx),
            _ => {
                if is_public_or_global(node, ctx) {
                    check_params(node, ctx);
                }
            }
        }
    }
}

fn check_params(m: Node, ctx: &mut Ctx) {
    let Some(params) = m.child_by_field_name("parameters") else {
        return;
    };
    let mut c = params.walk();
    for p in params.named_children(&mut c) {
        if p.kind() == "formal_parameter"
            && p.child_by_field_name("type")
                .is_some_and(|t| eq_ci(ctx.text(t), "boolean"))
        {
            ctx.report(p, MESSAGE);
        }
    }
}

/// A Boolean property's setter takes a Boolean `value`; the accessor's own
/// modifier wins over the property's.
fn check_setters(prop: Node, ctx: &mut Ctx) {
    if !prop
        .child_by_field_name("type")
        .is_some_and(|t| eq_ci(ctx.text(t), "boolean"))
    {
        return;
    }
    let mut c = prop.walk();
    let Some(list) = prop
        .named_children(&mut c)
        .find(|n| n.kind() == "accessor_list")
    else {
        return;
    };
    let mut lc = list.walk();
    for acc in list.named_children(&mut lc) {
        let mut ac = acc.walk();
        if !acc.children(&mut ac).any(|t| t.kind() == "set") {
            continue;
        }
        let decl = if modifiers(acc).is_some() { acc } else { prop };
        if is_public_or_global(decl, ctx) {
            ctx.report(acc, MESSAGE);
        }
    }
}

fn is_public_or_global(decl: Node, ctx: &Ctx) -> bool {
    has_modifier(decl, "public", ctx) || has_modifier(decl, "global", ctx)
}
