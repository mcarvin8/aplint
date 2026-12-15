//! PMD category `bestpractices` (codes `AL1xx`).

use super::Rule;

mod apex_assertions_should_include_message;
mod apex_unit_test_class_should_have_asserts;
mod apex_unit_test_class_should_have_run_as;
mod apex_unit_test_class_should_have_run_relevant_tests_annotation;
mod apex_unit_test_method_should_have_is_test_annotation;
mod apex_unit_test_should_not_use_see_all_data_true;
mod avoid_future_annotation;
mod avoid_global_modifier;
mod avoid_logic_in_trigger;
mod debugs_should_use_logging_level;
mod queueable_without_finalizer;
mod test_classes;
mod unused_local_variable;

pub(crate) fn rules() -> Vec<&'static dyn Rule> {
    vec![
        &apex_unit_test_class_should_have_asserts::ApexUnitTestClassShouldHaveAsserts,
        &apex_assertions_should_include_message::ApexAssertionsShouldIncludeMessage,
        &apex_unit_test_method_should_have_is_test_annotation::ApexUnitTestMethodShouldHaveIsTestAnnotation,
        &apex_unit_test_should_not_use_see_all_data_true::ApexUnitTestShouldNotUseSeeAllDataTrue,
        &avoid_global_modifier::AvoidGlobalModifier,
        &avoid_logic_in_trigger::AvoidLogicInTrigger,
        &debugs_should_use_logging_level::DebugsShouldUseLoggingLevel,
        &unused_local_variable::UnusedLocalVariable,
        &apex_unit_test_class_should_have_run_as::ApexUnitTestClassShouldHaveRunAs,
        &apex_unit_test_class_should_have_run_relevant_tests_annotation::ApexUnitTestClassShouldHaveRunRelevantTestsAnnotation,
        &avoid_future_annotation::AvoidFutureAnnotation,
        &queueable_without_finalizer::QueueableWithoutFinalizer,
    ]
}
