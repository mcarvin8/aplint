use crate::rules::prelude::*;

pub struct ExcessiveParameterList;

/// PMD's default `minimum`.
const MINIMUM: usize = 4;

impl Rule for ExcessiveParameterList {
    fn meta(&self) -> &'static Meta {
        &Meta {
            code: "AL302",
            name: "ExcessiveParameterList",
            category: Category::Design,
            severity: Severity::Info,
            description: "Long parameter lists are hard to use; group parameters into a class.",
            kinds: &["method_declaration", "constructor_declaration"],
        }
    }

    fn check(&self, node: Node, ctx: &mut Ctx) {
        let Some(params) = node.child_by_field_name("parameters") else {
            return;
        };
        let mut c = params.walk();
        let count = params
            .named_children(&mut c)
            .filter(|p| p.kind() == "formal_parameter")
            .count();
        if count >= MINIMUM {
            let anchor = node.child_by_field_name("name").unwrap_or(node);
            ctx.report(
                anchor,
                format!("Avoid long parameter lists ({count} parameters)"),
            );
        }
    }
}
