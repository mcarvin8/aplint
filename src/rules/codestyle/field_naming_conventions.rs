use super::check_name;
use crate::rules::prelude::*;

pub struct FieldNamingConventions;

/// A field declaration that is a property (`{ get; set; }`).
pub(super) fn is_property(decl: Node) -> bool {
    let mut c = decl.walk();
    decl.named_children(&mut c)
        .any(|n| n.kind() == "accessor_list")
}

/// A local variable declaration that PMD treats as a field: one at the top of
/// a trigger, or at the top level of anonymous Apex.
pub(super) fn is_top_level_var(decl: Node) -> bool {
    match decl.parent() {
        Some(p) if p.kind() == "parser_output" => true,
        Some(b) if b.kind() == "block" => b.parent().is_some_and(|t| t.kind() == "trigger_body"),
        _ => false,
    }
}

impl Rule for FieldNamingConventions {
    fn meta(&self) -> &'static Meta {
        &Meta {
            code: "AL208",
            name: "FieldNamingConventions",
            category: Category::CodeStyle,
            severity: Severity::Info,
            description: "Constants and enum values should be ALL_CAPS, other fields camelCase.",
            kinds: &[
                "field_declaration",
                "enum_constant",
                "local_variable_declaration",
            ],
        }
    }

    fn check(&self, node: Node, ctx: &mut Ctx) {
        let opts = &ctx.options.field_naming_conventions;
        match node.kind() {
            "enum_constant" => {
                if let Some(name) = node.child_by_field_name("name") {
                    let p = &opts.enum_constant_pattern;
                    check_name(name, "enum constant field", p, ctx);
                }
                return;
            }
            "field_declaration" if is_property(node) => return,
            "field_declaration" => {}
            _ if !is_top_level_var(node) => return,
            _ => {}
        }
        let is_final = has_modifier(node, "final", ctx);
        let is_static = has_modifier(node, "static", ctx);
        let (what, p) = match (is_final, is_static) {
            (true, true) => ("constant field", &opts.constant_pattern),
            (true, false) => ("final field", &opts.final_pattern),
            (false, true) => ("static field", &opts.static_pattern),
            _ => ("instance field", &opts.instance_pattern),
        };
        let mut c = node.walk();
        for d in node.children_by_field_name("declarator", &mut c) {
            if let Some(name) = d.child_by_field_name("name") {
                check_name(name, what, p, ctx);
            }
        }
    }
}
