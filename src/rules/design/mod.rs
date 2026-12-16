//! PMD category `design` (codes `AL3xx`).

use super::Rule;

mod avoid_boolean_method_parameters;
mod avoid_deeply_nested_if_stmts;
mod cognitive_complexity;
mod cyclomatic_complexity;
mod excessive_parameter_list;
mod excessive_public_count;
mod ncss_count;
mod std_cyclomatic_complexity;
mod too_many_fields;
mod unused_method;

pub(crate) fn rules() -> Vec<&'static dyn Rule> {
    vec![
        &avoid_deeply_nested_if_stmts::AvoidDeeplyNestedIfStmts,
        &excessive_parameter_list::ExcessiveParameterList,
        &cyclomatic_complexity::CyclomaticComplexity,
        &cognitive_complexity::CognitiveComplexity,
        &std_cyclomatic_complexity::StdCyclomaticComplexity,
        &avoid_boolean_method_parameters::AvoidBooleanMethodParameters,
        &excessive_public_count::ExcessivePublicCount,
        &too_many_fields::TooManyFields,
        &ncss_count::NcssCount,
        &unused_method::UnusedMethod,
    ]
}
