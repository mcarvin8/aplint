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
        let opts = &ctx.options.one_declaration_per_line;
        if !opts.report_in_for_loop_initializer
            && node.parent().is_some_and(|p| p.kind() == "for_statement")
        {
            return;
        }
        let mut c = node.walk();
        let rows: Vec<usize> = node
            .children_by_field_name("declarator", &mut c)
            .map(|d| d.start_position().row)
            .collect();
        // Strict mode reports any combined declaration; otherwise only
        // declarators that share a line.
        let combined = if opts.strict_mode {
            rows.len() > 1
        } else {
            rows.windows(2).any(|w| w[0] == w[1])
        };
        if combined {
            ctx.report(node, "Use one declaration per line");
        }
    }
}
