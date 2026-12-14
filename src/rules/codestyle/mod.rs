//! PMD category `codestyle` (codes `AL2xx`).

use super::Rule;

mod braces;
mod class_naming_conventions;
mod method_naming_conventions;
mod one_declaration_per_line;

pub(crate) fn rules() -> Vec<&'static dyn Rule> {
    vec![
        &class_naming_conventions::ClassNamingConventions,
        &method_naming_conventions::MethodNamingConventions,
        &braces::IfStmtsMustUseBraces,
        &braces::IfElseStmtsMustUseBraces,
        &braces::ForLoopsMustUseBraces,
        &braces::WhileLoopsMustUseBraces,
        &one_declaration_per_line::OneDeclarationPerLine,
    ]
}
