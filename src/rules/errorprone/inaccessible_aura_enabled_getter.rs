use crate::rules::prelude::*;

pub struct InaccessibleAuraEnabledGetter;

impl Rule for InaccessibleAuraEnabledGetter {
    fn meta(&self) -> &'static Meta {
        &Meta {
            code: "AL414",
            name: "InaccessibleAuraEnabledGetter",
            category: Category::ErrorProne,
            severity: Severity::Warning,
            description: "Lightning components can't read an `@AuraEnabled` property through a \
                          private or protected getter.",
            kinds: &["accessor_list"],
        }
    }

    fn check(&self, node: Node, ctx: &mut Ctx) {
        let Some(prop) = node.parent() else {
            return;
        };
        if annotation(prop, "AuraEnabled", ctx).is_none() {
            return;
        }
        let mut c = node.walk();
        for acc in node.named_children(&mut c) {
            let mut ac = acc.walk();
            let is_get = acc.children(&mut ac).any(|t| t.kind() == "get");
            if is_get && (has_modifier(acc, "private", ctx) || has_modifier(acc, "protected", ctx))
            {
                let at = prop
                    .child_by_field_name("declarator")
                    .and_then(|d| d.child_by_field_name("name"))
                    .unwrap_or(prop);
                ctx.report(
                    at,
                    "AuraEnabled getter must be public or global if is referenced in Lightning \
                     components",
                );
            }
        }
    }
}
