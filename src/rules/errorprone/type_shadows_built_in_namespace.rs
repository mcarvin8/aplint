use super::builtin_types::{SCHEMA, SYSTEM};
use crate::rules::prelude::*;

pub struct TypeShadowsBuiltInNamespace;

impl Rule for TypeShadowsBuiltInNamespace {
    fn meta(&self) -> &'static Meta {
        &Meta {
            code: "AL416",
            name: "TypeShadowsBuiltInNamespace",
            category: Category::ErrorProne,
            severity: Severity::Warning,
            description: "A top-level class, interface or enum named like a `System` or `Schema` \
                          type hides the built-in type.",
            kinds: &[
                "class_declaration",
                "interface_declaration",
                "enum_declaration",
            ],
        }
    }

    fn check(&self, node: Node, ctx: &mut Ctx) {
        if node.parent().is_none_or(|p| p.kind() != "parser_output") {
            return;
        }
        let Some(name) = node.child_by_field_name("name") else {
            return;
        };
        let lower = ctx.text(name).to_ascii_lowercase();
        for (ns, types) in [("System", SYSTEM), ("Schema", SCHEMA)] {
            if types.binary_search(&lower.as_str()).is_ok() {
                ctx.report(
                    name,
                    format!(
                        "This name causes a collision with a class, enum, or interface used in \
                         the `{ns}` namespace. Please choose a different name."
                    ),
                );
            }
        }
    }
}
