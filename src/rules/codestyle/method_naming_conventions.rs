use crate::rules::prelude::*;

pub struct MethodNamingConventions;

/// PMD's default pattern: `[a-z][a-zA-Z0-9]*`.
fn is_camel_case(s: &str) -> bool {
    let mut chars = s.chars();
    chars.next().is_some_and(|c| c.is_ascii_lowercase()) && chars.all(|c| c.is_ascii_alphanumeric())
}

impl Rule for MethodNamingConventions {
    fn meta(&self) -> &'static Meta {
        &Meta {
            code: "AL202",
            name: "MethodNamingConventions",
            category: Category::CodeStyle,
            severity: Severity::Info,
            description: "Method names should be camelCase without underscores.",
            kinds: &["method_declaration"],
        }
    }

    fn check(&self, node: Node, ctx: &mut Ctx) {
        // Top-level methods (anonymous Apex saved as a .cls) aren't checked by PMD.
        if enclosing(node, TYPE_DECLS).is_none() {
            return;
        }
        let Some(name) = node.child_by_field_name("name") else {
            return;
        };
        let text = ctx.text(name);
        if !is_camel_case(text) {
            ctx.report(
                name,
                format!("The method name '{text}' doesn't match '[a-z][a-zA-Z0-9]*'"),
            );
        }
    }
}
