use crate::rules::prelude::*;

pub struct TooManyFields;

impl Rule for TooManyFields {
    fn meta(&self) -> &'static Meta {
        &Meta {
            code: "AL308",
            name: "TooManyFields",
            category: Category::Design,
            severity: Severity::Info,
            description: "A class with more than 15 fields (constants and properties aside) \
                          probably holds several concepts.",
            kinds: &["class_declaration"],
        }
    }

    fn check(&self, node: Node, ctx: &mut Ctx) {
        let Some(body) = node.child_by_field_name("body") else {
            return;
        };
        let mut count = 0;
        let mut c = body.walk();
        for f in body.named_children(&mut c) {
            if f.kind() != "field_declaration"
                || (has_modifier(f, "final", ctx) && has_modifier(f, "static", ctx))
            {
                continue;
            }
            let mut fc = f.walk();
            if f.named_children(&mut fc)
                .any(|n| n.kind() == "accessor_list")
            {
                continue;
            }
            let mut dc = f.walk();
            count += f.children_by_field_name("declarator", &mut dc).count();
        }
        if count > ctx.options.too_many_fields.maxfields
            && let Some(name) = node.child_by_field_name("name")
        {
            ctx.report(name, "Too many fields");
        }
    }
}
