use crate::rules::prelude::*;

pub struct EmptyStatementBlock;

/// A `{ }` holding nothing but comments.
fn is_empty(n: Node) -> bool {
    matches!(n.kind(), "block" | "constructor_body") && {
        let mut c = n.walk();
        n.named_children(&mut c).all(is_comment)
    }
}

impl Rule for EmptyStatementBlock {
    fn meta(&self) -> &'static Meta {
        &Meta {
            code: "AL413",
            name: "EmptyStatementBlock",
            category: Category::ErrorProne,
            severity: Severity::Warning,
            description: "Empty method bodies and empty blocks inside methods do nothing.",
            kinds: &[
                "method_declaration",
                "constructor_declaration",
                "static_initializer",
                "accessor_declaration",
            ],
        }
    }

    fn check(&self, node: Node, ctx: &mut Ctx) {
        let body = if node.kind() == "static_initializer" {
            let mut c = node.walk();
            node.named_children(&mut c).find(|b| b.kind() == "block")
        } else {
            node.child_by_field_name("body")
        };
        let Some(body) = body else {
            return;
        };
        if is_empty(body) {
            let opts = &ctx.options.empty_statement_block;
            let ctor = node.kind() == "constructor_declaration";
            let exempt = has_modifier(node, "abstract", ctx)
                || (!opts.report_empty_virtual_method && has_modifier(node, "virtual", ctx))
                || (!opts.report_empty_private_no_arg_constructor
                    && ctor
                    && has_modifier(node, "private", ctx)
                    && node
                        .child_by_field_name("parameters")
                        .is_some_and(|p| p.named_child_count() == 0));
            if !exempt {
                ctx.report(node, "Avoid empty block statements.");
            }
            return;
        }
        for_each_descendant(body, true, |b| {
            if is_empty(b) && b.parent().is_none_or(|p| p.kind() != "catch_clause") {
                ctx.report(b, "Avoid empty block statements.");
            }
        });
    }
}
