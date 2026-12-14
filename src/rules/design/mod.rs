//! PMD category `design` (codes `AL3xx`).

use super::Rule;

mod avoid_deeply_nested_if_stmts;
mod cognitive_complexity;
mod cyclomatic_complexity;
mod excessive_parameter_list;
mod std_cyclomatic_complexity;

pub(crate) fn rules() -> Vec<&'static dyn Rule> {
    vec![
        &avoid_deeply_nested_if_stmts::AvoidDeeplyNestedIfStmts,
        &excessive_parameter_list::ExcessiveParameterList,
        &cyclomatic_complexity::CyclomaticComplexity,
        &cognitive_complexity::CognitiveComplexity,
        &std_cyclomatic_complexity::StdCyclomaticComplexity,
    ]
}
