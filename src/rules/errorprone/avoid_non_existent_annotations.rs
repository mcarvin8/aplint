use crate::rules::prelude::*;

pub struct AvoidNonExistentAnnotations;

impl Rule for AvoidNonExistentAnnotations {
    fn meta(&self) -> &'static Meta {
        &Meta {
            code: "AL411",
            name: "AvoidNonExistentAnnotations",
            category: Category::ErrorProne,
            severity: Severity::Warning,
            description: "Annotations Apex doesn't know compile today but may break the code in \
                          a future release.",
            kinds: &[
                "class_declaration",
                "interface_declaration",
                "enum_declaration",
                "method_declaration",
                "constructor_declaration",
                "field_declaration",
            ],
        }
    }

    fn check(&self, node: Node, ctx: &mut Ctx) {
        let Some(mods) = modifiers(node) else {
            return;
        };
        let mut c = mods.walk();
        let unknown = mods
            .named_children(&mut c)
            .filter(|a| {
                a.kind() == "annotation"
                    && a.child_by_field_name("name").is_some_and(|n| {
                        let raw = ctx.text(n);
                        !KNOWN_ANNOTATIONS.iter().any(|k| eq_ci(k, raw))
                    })
            })
            .count();
        if unknown == 0 {
            return;
        }
        // PMD reports each field of `@Foo Integer a, b;` (a property once).
        let mut names = Vec::new();
        if node.kind() == "field_declaration" {
            let mut c = node.walk();
            names.extend(
                node.children_by_field_name("declarator", &mut c)
                    .filter_map(|d| d.child_by_field_name("name")),
            );
            if names.len() > 1 && is_property(node) {
                names.truncate(1);
            }
        } else {
            names.extend(node.child_by_field_name("name"));
        }
        for name in names {
            for _ in 0..unknown {
                ctx.report(
                    name,
                    "Use of non existent annotations will lead to broken Apex code which will \
                     not compile in the future.",
                );
            }
        }
    }
}

/// A field declaration that is a property (`{ get; set; }`).
fn is_property(decl: Node) -> bool {
    let mut c = decl.walk();
    decl.named_children(&mut c)
        .any(|n| n.kind() == "accessor_list")
}
