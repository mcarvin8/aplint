use crate::rules::prelude::*;

pub struct AnnotationsNamingConventions;

impl Rule for AnnotationsNamingConventions {
    fn meta(&self) -> &'static Meta {
        &Meta {
            code: "AL212",
            name: "AnnotationsNamingConventions",
            category: Category::CodeStyle,
            severity: Severity::Info,
            description: "Annotations should be PascalCase, e.g. `@IsTest`. Each annotation is \
                          reported once (PMD reports one on a property two or three times).",
            kinds: &["annotation"],
        }
    }

    fn check(&self, node: Node, ctx: &mut Ctx) {
        let Some(name) = node.child_by_field_name("name") else {
            return;
        };
        let raw = ctx.text(name);
        if let Some(canon) = KNOWN_ANNOTATIONS.iter().find(|a| eq_ci(a, raw))
            && *canon != raw
        {
            ctx.report(
                node,
                format!("The annotation @{raw} should be in PascalCase: @{canon}"),
            );
        }
    }
}
