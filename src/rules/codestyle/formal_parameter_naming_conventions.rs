use super::check_name;
use crate::rules::prelude::*;

pub struct FormalParameterNamingConventions;

impl Rule for FormalParameterNamingConventions {
    fn meta(&self) -> &'static Meta {
        &Meta {
            code: "AL209",
            name: "FormalParameterNamingConventions",
            category: Category::CodeStyle,
            severity: Severity::Info,
            description: "Method and constructor parameter names should be camelCase.",
            kinds: &["formal_parameter"],
        }
    }

    fn check(&self, node: Node, ctx: &mut Ctx) {
        // PMD doesn't check catch parameters.
        if node.parent().is_some_and(|p| p.kind() == "catch_clause") {
            return;
        }
        let Some(name) = node.child_by_field_name("name") else {
            return;
        };
        let opts = &ctx.options.formal_parameter_naming_conventions;
        let (what, p) = if has_modifier(node, "final", ctx) {
            (
                "final method parameter",
                &opts.final_method_parameter_pattern,
            )
        } else {
            ("method parameter", &opts.method_parameter_pattern)
        };
        check_name(name, what, p, ctx);
    }
}
