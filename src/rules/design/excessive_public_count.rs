use crate::rules::prelude::*;

pub struct ExcessivePublicCount;

impl Rule for ExcessivePublicCount {
    fn meta(&self) -> &'static Meta {
        &Meta {
            code: "AL307",
            name: "ExcessivePublicCount",
            category: Category::Design,
            severity: Severity::Info,
            description: "A class with 20+ public methods, fields and properties does too much. \
                          Like PMD, `global` members and static fields and properties aren't \
                          counted.",
            kinds: &["class_declaration"],
        }
    }

    fn check(&self, node: Node, ctx: &mut Ctx) {
        let Some(body) = node.child_by_field_name("body") else {
            return;
        };
        let mut count = 0;
        let mut c = body.walk();
        for m in body.named_children(&mut c) {
            count += match m.kind() {
                "method_declaration" | "constructor_declaration" => {
                    usize::from(has_modifier(m, "public", ctx))
                }
                // A field statement (`Integer a, b;`) or a property counts once.
                "field_declaration" => {
                    usize::from(has_modifier(m, "public", ctx) && !has_modifier(m, "static", ctx))
                }
                _ => 0,
            };
        }
        let limit = ctx.options.excessive_public_count.minimum;
        if count >= limit
            && let Some(name) = node.child_by_field_name("name")
        {
            let text = ctx.text(name);
            ctx.report(
                name,
                format!(
                    "The class {text} has {count} public methods, attributes, and properties \
                     (limit: {limit})"
                ),
            );
        }
    }
}
