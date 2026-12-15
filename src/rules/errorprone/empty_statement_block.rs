use crate::rules::prelude::*;

pub struct EmptyStatementBlock;

/// A `{ }` holding nothing but comments.
fn is_empty(n: Node) -> bool {
    let mut c = n.walk();
    n.named_children(&mut c).all(is_comment)
}

const MESSAGE: &str = "Avoid empty block statements.";

impl Rule for EmptyStatementBlock {
    fn meta(&self) -> &'static Meta {
        &Meta {
            code: "AL413",
            name: "EmptyStatementBlock",
            category: Category::ErrorProne,
            severity: Severity::Warning,
            description: "Empty method bodies and empty blocks inside methods do nothing.",
            kinds: &["block", "constructor_body"],
        }
    }

    // Empty blocks are rare, so the ancestor walk (`Node::parent` is slow in
    // wide classes) only runs for them.
    fn check(&self, node: Node, ctx: &mut Ctx) {
        if !is_empty(node) {
            return;
        }
        let Some(parent) = node.parent() else {
            return;
        };
        match parent.kind() {
            // An empty body: PMD reports the method (its modifiers).
            "method_declaration" | "constructor_declaration" | "accessor_declaration" => {
                let opts = &ctx.options.empty_statement_block;
                let exempt = has_modifier(parent, "abstract", ctx)
                    || (!opts.report_empty_virtual_method && has_modifier(parent, "virtual", ctx))
                    || (!opts.report_empty_private_no_arg_constructor
                        && parent.kind() == "constructor_declaration"
                        && has_modifier(parent, "private", ctx)
                        && parent
                            .child_by_field_name("parameters")
                            .is_some_and(|p| p.named_child_count() == 0));
                if !exempt {
                    ctx.report(parent, MESSAGE);
                }
            }
            "static_initializer" => ctx.report(parent, MESSAGE),
            // Empty catch blocks are `EmptyCatchBlock`'s.
            "catch_clause" => {}
            // A nested block counts only inside a method, not in an instance
            // initializer or at the top of a trigger.
            _ => {
                let in_method = std::iter::successors(Some(parent), |p| p.parent())
                    .map(|p| p.kind())
                    .find(|k| {
                        matches!(
                            *k,
                            "method_declaration"
                                | "constructor_declaration"
                                | "accessor_declaration"
                                | "static_initializer"
                                | "class_body"
                                | "trigger_body"
                                | "parser_output"
                        )
                    })
                    .is_some_and(|k| !matches!(k, "class_body" | "trigger_body" | "parser_output"));
                if in_method {
                    ctx.report(node, MESSAGE);
                }
            }
        }
    }
}
