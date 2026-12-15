use super::field_naming_conventions::is_property;
use crate::rules::prelude::*;

pub struct FieldDeclarationsShouldBeAtStart;

impl Rule for FieldDeclarationsShouldBeAtStart {
    fn meta(&self) -> &'static Meta {
        &Meta {
            code: "AL213",
            name: "FieldDeclarationsShouldBeAtStart",
            category: Category::CodeStyle,
            severity: Severity::Info,
            description: "Fields should be declared before methods, constructors, initializer \
                          blocks and inner classes.",
            kinds: &["class_declaration"],
        }
    }

    fn check(&self, node: Node, ctx: &mut Ctx) {
        let Some(body) = node.child_by_field_name("body") else {
            return;
        };
        let mut c = body.walk();
        let Some(first) = body
            .named_children(&mut c)
            .filter(|m| {
                matches!(
                    m.kind(),
                    "method_declaration"
                        | "constructor_declaration"
                        | "class_declaration"
                        | "block"
                        | "static_initializer"
                )
            })
            .map(|m| m.start_byte())
            .min()
        else {
            return;
        };
        let mut c = body.walk();
        for f in body.named_children(&mut c) {
            if f.kind() != "field_declaration" || is_property(f) {
                continue;
            }
            let mut dc = f.walk();
            for d in f.children_by_field_name("declarator", &mut dc) {
                if let Some(name) = d.child_by_field_name("name")
                    && name.start_byte() > first
                {
                    let text = ctx.text(name);
                    ctx.report(
                        name,
                        format!(
                            "Field declaration for '{text}' should be before method \
                             declarations in its class"
                        ),
                    );
                }
            }
        }
    }
}
