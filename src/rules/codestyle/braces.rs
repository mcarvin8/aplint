//! The four PMD `*MustUseBraces` rules.

use crate::rules::prelude::*;

fn unbraced(n: Option<Node>) -> Option<Node> {
    n.filter(|b| b.kind() != "block")
}

pub struct IfStmtsMustUseBraces;

impl Rule for IfStmtsMustUseBraces {
    fn meta(&self) -> &'static Meta {
        &Meta {
            code: "AL203",
            name: "IfStmtsMustUseBraces",
            category: Category::CodeStyle,
            severity: Severity::Info,
            description: "if statements without braces invite bugs when lines are added.",
            kinds: &["if_statement"],
        }
    }

    fn check(&self, node: Node, ctx: &mut Ctx) {
        if let Some(stmt) = unbraced(node.child_by_field_name("consequence")) {
            ctx.report(stmt, "Use braces for if statements");
        }
    }
}

pub struct IfElseStmtsMustUseBraces;

impl Rule for IfElseStmtsMustUseBraces {
    fn meta(&self) -> &'static Meta {
        &Meta {
            code: "AL204",
            name: "IfElseStmtsMustUseBraces",
            category: Category::CodeStyle,
            severity: Severity::Info,
            description: "if/else branches without braces invite bugs when lines are added.",
            kinds: &["if_statement"],
        }
    }

    fn check(&self, node: Node, ctx: &mut Ctx) {
        // Like PMD: every unbraced non-empty branch, so the `if` branch is
        // reported here too (overlapping IfStmtsMustUseBraces), plus a bare
        // `else stmt;`. `else if` chains are fine.
        if let Some(stmt) =
            unbraced(node.child_by_field_name("consequence")).filter(|s| s.is_named())
        {
            ctx.report(stmt, "Use braces for if branches");
        }
        if let Some(alt) = unbraced(node.child_by_field_name("alternative"))
            .filter(|a| a.kind() != "if_statement" && a.is_named())
        {
            ctx.report(alt, "Use braces for else branches");
        }
    }
}

pub struct ForLoopsMustUseBraces;

impl Rule for ForLoopsMustUseBraces {
    fn meta(&self) -> &'static Meta {
        &Meta {
            code: "AL205",
            name: "ForLoopsMustUseBraces",
            category: Category::CodeStyle,
            severity: Severity::Info,
            description: "for loops without braces invite bugs when lines are added.",
            kinds: &["for_statement", "enhanced_for_statement"],
        }
    }

    fn check(&self, node: Node, ctx: &mut Ctx) {
        if let Some(stmt) = unbraced(node.child_by_field_name("body")) {
            ctx.report(stmt, "Use braces for for loops");
        }
    }
}

pub struct WhileLoopsMustUseBraces;

impl Rule for WhileLoopsMustUseBraces {
    fn meta(&self) -> &'static Meta {
        &Meta {
            code: "AL206",
            name: "WhileLoopsMustUseBraces",
            category: Category::CodeStyle,
            severity: Severity::Info,
            description: "while loops without braces invite bugs when lines are added.",
            kinds: &["while_statement"],
        }
    }

    fn check(&self, node: Node, ctx: &mut Ctx) {
        if let Some(stmt) = unbraced(node.child_by_field_name("body")) {
            ctx.report(stmt, "Use braces for while loops");
        }
    }
}
