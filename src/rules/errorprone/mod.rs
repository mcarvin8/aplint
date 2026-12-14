//! PMD category `errorprone` (codes `AL4xx`).

use super::Rule;

mod apex_csrf;
mod avoid_direct_access_trigger_map;
mod avoid_hardcoding_id;
mod empty_blocks;
mod empty_catch_block;
mod method_with_same_name_as_enclosing_class;
mod override_both_equals_and_hashcode;
mod test_methods_must_be_in_test_classes;

pub(crate) fn rules() -> Vec<&'static dyn Rule> {
    vec![
        &empty_catch_block::EmptyCatchBlock,
        &avoid_hardcoding_id::AvoidHardcodingId,
        &avoid_direct_access_trigger_map::AvoidDirectAccessTriggerMap,
        &empty_blocks::EmptyIfStmt,
        &empty_blocks::EmptyWhileStmt,
        &empty_blocks::EmptyTryOrFinallyBlock,
        &method_with_same_name_as_enclosing_class::MethodWithSameNameAsEnclosingClass,
        &override_both_equals_and_hashcode::OverrideBothEqualsAndHashcode,
        &test_methods_must_be_in_test_classes::TestMethodsMustBeInTestClasses,
        &apex_csrf::ApexCSRF,
    ]
}
