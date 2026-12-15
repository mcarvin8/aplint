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
            kinds: &["class_declaration"],
        }
    }

    fn check(&self, node: Node, ctx: &mut Ctx) {
        if !crate::rules::contains_ci(ctx.src, "auraenabled") {
            return;
        }
        let Some(body) = node.child_by_field_name("body") else {
            return;
        };
        let mut c = body.walk();
        for prop in body.named_children(&mut c) {
            if prop.kind() != "field_declaration" {
                continue;
            }
            let mut pc = prop.walk();
            let Some(list) = prop
                .named_children(&mut pc)
                .find(|n| n.kind() == "accessor_list")
            else {
                continue;
            };
            if annotation(prop, "AuraEnabled", ctx).is_none() {
                continue;
            }
            let mut lc = list.walk();
            for acc in list.named_children(&mut lc) {
                let mut ac = acc.walk();
                let is_get = acc.children(&mut ac).any(|t| t.kind() == "get");
                if is_get
                    && (has_modifier(acc, "private", ctx) || has_modifier(acc, "protected", ctx))
                {
                    let at = prop
                        .child_by_field_name("declarator")
                        .and_then(|d| d.child_by_field_name("name"))
                        .unwrap_or(prop);
                    ctx.report(
                        at,
                        "AuraEnabled getter must be public or global if is referenced in \
                         Lightning components",
                    );
                }
            }
        }
    }
}
