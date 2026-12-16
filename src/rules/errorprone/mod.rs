//! PMD category `errorprone` (codes `AL4xx`).

use super::Rule;
mod avoid_interface_as_map_key;

mod apex_csrf;
mod avoid_direct_access_trigger_map;
mod avoid_hardcoding_id;
mod avoid_non_existent_annotations;
mod avoid_stateful_database_result;
mod builtin_types;
mod empty_blocks;
mod empty_catch_block;
mod empty_statement_block;
mod inaccessible_aura_enabled_getter;
mod invocable_class_no_arg_constructor;
mod method_with_same_name_as_enclosing_class;
mod override_both_equals_and_hashcode;
mod test_methods_must_be_in_test_classes;
mod type_shadows_built_in_namespace;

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
        &avoid_non_existent_annotations::AvoidNonExistentAnnotations,
        &avoid_stateful_database_result::AvoidStatefulDatabaseResult,
        &empty_statement_block::EmptyStatementBlock,
        &inaccessible_aura_enabled_getter::InaccessibleAuraEnabledGetter,
        &invocable_class_no_arg_constructor::InvocableClassNoArgConstructor,
        &type_shadows_built_in_namespace::TypeShadowsBuiltInNamespace,
        &avoid_interface_as_map_key::AvoidInterfaceAsMapKey,
    ]
}
