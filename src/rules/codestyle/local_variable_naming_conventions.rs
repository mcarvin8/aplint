use super::check_name;
use super::field_naming_conventions::is_top_level_var;
use crate::rules::prelude::*;

pub struct LocalVariableNamingConventions;

impl Rule for LocalVariableNamingConventions {
    fn meta(&self) -> &'static Meta {
        &Meta {
            code: "AL210",
            name: "LocalVariableNamingConventions",
            category: Category::CodeStyle,
            severity: Severity::Info,
            description: "Local variable names should be camelCase.",
            kinds: &["local_variable_declaration", "enhanced_for_statement"],
        }
    }

    fn check(&self, node: Node, ctx: &mut Ctx) {
        let opts = &ctx.options.local_variable_naming_conventions;
        let (what, p) = if has_modifier(node, "final", ctx) {
            ("final local variable", &opts.final_local_pattern)
        } else {
            ("local variable", &opts.local_pattern)
        };
        if node.kind() == "enhanced_for_statement" {
            if let Some(name) = node.child_by_field_name("name") {
                check_name(name, what, p, ctx);
            }
            return;
        }
        if is_top_level_var(node) {
            return;
        }
        let mut c = node.walk();
        for d in node.children_by_field_name("declarator", &mut c) {
            if let Some(name) = d.child_by_field_name("name") {
                check_name(name, what, p, ctx);
            }
        }
    }
}
