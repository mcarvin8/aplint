use crate::rules::prelude::*;

pub struct InvocableClassNoArgConstructor;

impl Rule for InvocableClassNoArgConstructor {
    fn meta(&self) -> &'static Meta {
        &Meta {
            code: "AL415",
            name: "InvocableClassNoArgConstructor",
            category: Category::ErrorProne,
            severity: Severity::Error,
            description: "A class with `@InvocableVariable` members needs an accessible \
                          no-argument constructor, or flows can't create it.",
            kinds: &["class_declaration"],
        }
    }

    fn check(&self, node: Node, ctx: &mut Ctx) {
        if !crate::rules::contains_ci(ctx.src, "invocablevariable") {
            return;
        }
        let Some(body) = node.child_by_field_name("body") else {
            return;
        };
        let mut c = body.walk();
        let members: Vec<Node> = body.named_children(&mut c).collect();
        if !members.iter().any(|m| {
            m.kind() == "field_declaration" && annotation(*m, "InvocableVariable", ctx).is_some()
        }) {
            return;
        }
        let global = has_modifier(node, "global", ctx);
        let mut ctors = members
            .iter()
            .filter(|m| m.kind() == "constructor_declaration")
            .peekable();
        if ctors.peek().is_none() {
            return;
        }
        let ok = ctors.any(|k| {
            k.child_by_field_name("parameters")
                .is_some_and(|p| p.named_child_count() == 0)
                && if global {
                    has_modifier(*k, "global", ctx)
                } else {
                    !has_modifier(*k, "private", ctx)
                }
        });
        if !ok && let Some(name) = node.child_by_field_name("name") {
            let text = ctx.text(name);
            ctx.report(
                name,
                format!(
                    "Class '{text}' defines @InvocableVariable fields but has no accessible \
                     no-argument constructor."
                ),
            );
        }
    }
}
