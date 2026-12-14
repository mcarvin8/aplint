use crate::rules::prelude::*;

pub struct AvoidDeeplyNestedIfStmts;

/// PMD's default `problemDepth`.
const PROBLEM_DEPTH: usize = 3;

/// Nesting depth of an `if`, counting itself. Like PMD, only an `if`'s
/// then-branch nests: code in its `else` (including `else if`) stays at the
/// `if`'s own depth.
pub(crate) fn if_depth(node: Node) -> usize {
    let mut depth = 1;
    let mut cur = node;
    for p in ancestors(node) {
        match p.kind() {
            "if_statement"
                if p.child_by_field_name("consequence")
                    .is_some_and(|c| c.id() == cur.id()) =>
            {
                depth += 1;
            }
            "method_declaration" | "constructor_declaration" | "class_body" | "trigger_body" => {
                break;
            }
            _ => {}
        }
        cur = p;
    }
    depth
}

impl Rule for AvoidDeeplyNestedIfStmts {
    fn meta(&self) -> &'static Meta {
        &Meta {
            code: "AL301",
            name: "AvoidDeeplyNestedIfStmts",
            category: Category::Design,
            severity: Severity::Warning,
            description: "Deeply nested if statements are hard to read; extract methods or use guard clauses.",
            kinds: &["if_statement"],
        }
    }

    fn check(&self, node: Node, ctx: &mut Ctx) {
        if if_depth(node) == PROBLEM_DEPTH {
            ctx.report(
                node,
                format!("Deeply nested if statement (depth {PROBLEM_DEPTH})"),
            );
        }
    }
}
