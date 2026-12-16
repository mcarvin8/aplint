use crate::rules::prelude::*;

pub struct AvoidInterfaceAsMapKey;

impl Rule for AvoidInterfaceAsMapKey {
    fn meta(&self) -> &'static Meta {
        &Meta {
            code: "AL417",
            name: "AvoidInterfaceAsMapKey",
            category: Category::ErrorProne,
            severity: Severity::Warning,
            description: "Map lookups can fail when an abstract implementation overrides equals or hashCode. Interfaces are matched by simple name.",
            kinds: &[
                "field_declaration",
                "local_variable_declaration",
                "formal_parameter",
            ],
        }
    }
    fn check(&self, n: Node, ctx: &mut Ctx) {
        let Some(project) = ctx.project else { return };
        if project.risky.is_empty() {
            return;
        }
        let Some(ty) = n
            .child_by_field_name("type")
            .filter(|t| t.kind() == "generic_type")
        else {
            return;
        };
        if !ty
            .named_child(0)
            .is_some_and(|t| eq_ci(ctx.text(t), "Map") || eq_ci(ctx.text(t), "System.Map"))
        {
            return;
        }
        let mut c = ty.walk();
        let Some(key) = ty
            .named_children(&mut c)
            .find(|t| t.kind() == "type_arguments")
            .and_then(|args| {
                let mut cursor = args.walk();
                args.named_children(&mut cursor).find(|t| !is_comment(*t))
            })
        else {
            return;
        };
        if project
            .risky
            .contains(&crate::project::simple(ctx.text(key)))
        {
            ctx.report(
                key,
                format!("Avoid using interface {} as a Map key", ctx.text(key)),
            );
        }
    }
}
