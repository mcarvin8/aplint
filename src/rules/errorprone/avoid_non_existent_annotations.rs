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
            kinds: &["annotation"],
        }
    }

    fn check(&self, node: Node, ctx: &mut Ctx) {
        let Some(raw) = node.child_by_field_name("name").map(|n| ctx.text(n)) else {
            return;
        };
        if KNOWN_ANNOTATIONS.iter().any(|k| eq_ci(k, raw)) {
            return;
        }
        let Some(decl) = node
            .parent()
            .filter(|m| m.kind() == "modifiers")
            .and_then(|m| m.parent())
        else {
            return;
        };
        // PMD reports each field of `@Foo Integer a, b;` (a property once).
        let mut names = Vec::new();
        match decl.kind() {
            "field_declaration" => {
                let mut c = decl.walk();
                names.extend(
                    decl.children_by_field_name("declarator", &mut c)
                        .filter_map(|d| d.child_by_field_name("name")),
                );
                if is_property(decl) {
                    names.truncate(1);
                }
            }
            "class_declaration"
            | "interface_declaration"
            | "enum_declaration"
            | "method_declaration"
            | "constructor_declaration" => names.extend(decl.child_by_field_name("name")),
            _ => {}
        }
        for name in names {
            ctx.report(
                name,
                "Use of non existent annotations will lead to broken Apex code which will not \
                 compile in the future.",
            );
        }
    }
}

/// A field declaration that is a property (`{ get; set; }`).
fn is_property(decl: Node) -> bool {
    let mut c = decl.walk();
    decl.named_children(&mut c)
        .any(|n| n.kind() == "accessor_list")
}
