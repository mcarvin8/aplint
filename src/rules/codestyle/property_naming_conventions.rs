use super::check_name;
use super::field_naming_conventions::is_property;
use crate::rules::prelude::*;

pub struct PropertyNamingConventions;

impl Rule for PropertyNamingConventions {
    fn meta(&self) -> &'static Meta {
        &Meta {
            code: "AL211",
            name: "PropertyNamingConventions",
            category: Category::CodeStyle,
            severity: Severity::Info,
            description: "Property names should be camelCase.",
            kinds: &["field_declaration"],
        }
    }

    fn check(&self, node: Node, ctx: &mut Ctx) {
        if !is_property(node) {
            return;
        }
        let opts = &ctx.options.property_naming_conventions;
        let (what, p) = if has_modifier(node, "static", ctx) {
            ("static property", &opts.static_pattern)
        } else {
            ("instance property", &opts.instance_pattern)
        };
        let mut c = node.walk();
        for d in node.children_by_field_name("declarator", &mut c) {
            if let Some(name) = d.child_by_field_name("name") {
                check_name(name, what, p, ctx);
            }
        }
    }
}
