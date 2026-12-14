use crate::rules::prelude::*;

pub struct ClassNamingConventions;

/// PMD's default pattern: `[A-Z][a-zA-Z0-9_]*`.
fn is_pascal_case(s: &str) -> bool {
    let mut chars = s.chars();
    chars.next().is_some_and(|c| c.is_ascii_uppercase())
        && chars.all(|c| c.is_ascii_alphanumeric() || c == '_')
}

impl Rule for ClassNamingConventions {
    fn meta(&self) -> &'static Meta {
        &Meta {
            code: "AL201",
            name: "ClassNamingConventions",
            category: Category::CodeStyle,
            severity: Severity::Info,
            description: "Class, interface and enum names should be PascalCase.",
            kinds: &[
                "class_declaration",
                "interface_declaration",
                "enum_declaration",
            ],
        }
    }

    fn check(&self, node: Node, ctx: &mut Ctx) {
        let Some(name) = node.child_by_field_name("name") else {
            return;
        };
        let text = ctx.text(name);
        if !is_pascal_case(text) {
            let what = node.kind().trim_end_matches("_declaration");
            ctx.report(
                name,
                format!("The {what} name '{text}' doesn't match '[A-Z][a-zA-Z0-9_]*'"),
            );
        }
    }
}
