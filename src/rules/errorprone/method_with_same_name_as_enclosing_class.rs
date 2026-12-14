use crate::rules::prelude::*;

pub struct MethodWithSameNameAsEnclosingClass;

impl Rule for MethodWithSameNameAsEnclosingClass {
    fn meta(&self) -> &'static Meta {
        &Meta {
            code: "AL407",
            name: "MethodWithSameNameAsEnclosingClass",
            category: Category::ErrorProne,
            severity: Severity::Error,
            description: "A method named like its class looks like a constructor but isn't one.",
            kinds: &["method_declaration"],
        }
    }

    fn check(&self, node: Node, ctx: &mut Ctx) {
        let Some(class) = node.parent().and_then(|b| b.parent()) else {
            return;
        };
        if class.kind() != "class_declaration" {
            return;
        }
        let (Some(m), Some(c)) = (name_of(node, ctx), name_of(class, ctx)) else {
            return;
        };
        if eq_ci(m, c) {
            let anchor = node.child_by_field_name("name").unwrap_or(node);
            ctx.report(
                anchor,
                format!("Method '{m}' has the same name as its class; did you mean a constructor?"),
            );
        }
    }
}
