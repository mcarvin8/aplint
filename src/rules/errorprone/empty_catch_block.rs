use crate::rules::prelude::*;

pub struct EmptyCatchBlock;

impl Rule for EmptyCatchBlock {
    fn meta(&self) -> &'static Meta {
        &Meta {
            code: "AL401",
            name: "EmptyCatchBlock",
            category: Category::ErrorProne,
            severity: Severity::Warning,
            description: "Empty catch blocks swallow exceptions silently.",
            kinds: &["catch_clause"],
        }
    }

    fn check(&self, node: Node, ctx: &mut Ctx) {
        let Some(body) = node.child_by_field_name("body") else {
            return;
        };
        // Like PMD's defaults: comments don't count as content
        // (allowCommentedBlocks=false), and exceptions named `ignored` or
        // `expected` are exempt (allowExceptionNameRegex=^(ignored|expected)$).
        let mut c = node.walk();
        let exempt = node
            .named_children(&mut c)
            .find(|n| n.kind() == "formal_parameter")
            .and_then(|p| p.child_by_field_name("name"))
            .is_some_and(|n| matches!(ctx.text(n), "ignored" | "expected"));
        if !exempt && is_empty_block(body) {
            ctx.report(node, "Empty catch block; handle or log the exception");
        }
    }
}
