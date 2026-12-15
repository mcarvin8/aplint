//! PMD category `codestyle` (codes `AL2xx`).

use super::Rule;

mod annotations_naming_conventions;
mod braces;
mod class_naming_conventions;
mod field_declarations_should_be_at_start;
mod field_naming_conventions;
mod formal_parameter_naming_conventions;
mod local_variable_naming_conventions;
mod method_naming_conventions;
mod one_declaration_per_line;
mod property_naming_conventions;

use crate::rules::{Ctx, options::Pattern};
use tree_sitter::Node;

/// Report `name` unless it matches `pattern`, in PMD's naming-rule wording.
fn check_name(name: Node, what: &str, pattern: &Pattern, ctx: &mut Ctx) {
    let text = ctx.text(name);
    if !pattern.matches(text) {
        let msg = format!(
            "The {what} name '{text}' doesn't match '{}'",
            pattern.as_str()
        );
        ctx.report(name, msg);
    }
}

pub(crate) fn rules() -> Vec<&'static dyn Rule> {
    vec![
        &class_naming_conventions::ClassNamingConventions,
        &method_naming_conventions::MethodNamingConventions,
        &braces::IfStmtsMustUseBraces,
        &braces::IfElseStmtsMustUseBraces,
        &braces::ForLoopsMustUseBraces,
        &braces::WhileLoopsMustUseBraces,
        &one_declaration_per_line::OneDeclarationPerLine,
        &field_naming_conventions::FieldNamingConventions,
        &formal_parameter_naming_conventions::FormalParameterNamingConventions,
        &local_variable_naming_conventions::LocalVariableNamingConventions,
        &property_naming_conventions::PropertyNamingConventions,
        &annotations_naming_conventions::AnnotationsNamingConventions,
        &field_declarations_should_be_at_start::FieldDeclarationsShouldBeAtStart,
    ]
}
