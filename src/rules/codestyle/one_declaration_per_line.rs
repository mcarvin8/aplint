use crate::rules::prelude::*;

pub struct OneDeclarationPerLine;

impl Rule for OneDeclarationPerLine {
    fn meta(&self) -> &'static Meta {
        &Meta {
            code: "AL207",
            name: "OneDeclarationPerLine",
            category: Category::CodeStyle,
            severity: Severity::Info,
            description: "Declaring several variables on one line hurts readability.",
            kinds: &["local_variable_declaration", "field_declaration"],
        }
    }

    fn check(&self, node: Node, ctx: &mut Ctx) {
        // PMD (non-strict mode) ignores for-loop initialisers.
        if node.parent().is_some_and(|p| p.kind() == "for_statement") {
            return;
        }
        let mut c = node.walk();
        let rows: Vec<usize> = node
            .children_by_field_name("declarator", &mut c)
            .map(|d| d.start_position().row)
            .collect();
        // Non-strict mode: only declarators that share a line are reported.
        if rows.windows(2).any(|w| w[0] == w[1]) {
            ctx.report(node, "Use one declaration per line");
        }
    }
}
