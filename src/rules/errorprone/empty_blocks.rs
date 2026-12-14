//! PMD's `EmptyIfStmt`, `EmptyWhileStmt` and `EmptyTryOrFinallyBlock`.

use crate::rules::prelude::*;

pub struct EmptyIfStmt;

impl Rule for EmptyIfStmt {
    fn meta(&self) -> &'static Meta {
        &Meta {
            code: "AL404",
            name: "EmptyIfStmt",
            category: Category::ErrorProne,
            severity: Severity::Warning,
            description: "An if statement with an empty body does nothing.",
            kinds: &["if_statement"],
        }
    }

    fn check(&self, node: Node, ctx: &mut Ctx) {
        if node
            .child_by_field_name("consequence")
            .is_some_and(is_empty_block)
        {
            ctx.report(node, "Empty if statement");
        }
    }
}

pub struct EmptyWhileStmt;

impl Rule for EmptyWhileStmt {
    fn meta(&self) -> &'static Meta {
        &Meta {
            code: "AL405",
            name: "EmptyWhileStmt",
            category: Category::ErrorProne,
            severity: Severity::Warning,
            description: "A while loop with an empty body is a busy loop or a bug.",
            kinds: &["while_statement"],
        }
    }

    fn check(&self, node: Node, ctx: &mut Ctx) {
        // `while (x);` has an unnamed `;` body.
        if node
            .child_by_field_name("body")
            .is_some_and(|b| !b.is_named() || is_empty_block(b))
        {
            ctx.report(node, "Empty while statement");
        }
    }
}

pub struct EmptyTryOrFinallyBlock;

impl Rule for EmptyTryOrFinallyBlock {
    fn meta(&self) -> &'static Meta {
        &Meta {
            code: "AL406",
            name: "EmptyTryOrFinallyBlock",
            category: Category::ErrorProne,
            severity: Severity::Warning,
            description: "Empty try or finally blocks do nothing.",
            kinds: &["try_statement"],
        }
    }

    fn check(&self, node: Node, ctx: &mut Ctx) {
        if node.child_by_field_name("body").is_some_and(is_empty_block) {
            ctx.report(node, "Empty try block");
        }
        let mut c = node.walk();
        let fin = node
            .named_children(&mut c)
            .find(|n| n.kind() == "finally_clause");
        if let Some(fin) = fin {
            let mut c = fin.walk();
            if fin.named_children(&mut c).any(is_empty_block) {
                ctx.report(fin, "Empty finally block");
            }
        }
    }
}
