//! PMD category `performance` (codes `AL5xx`).

use super::Rule;

mod avoid_debug_statements;
mod avoid_non_restrictive_queries;
mod eagerly_loaded_describe_sobject_result;
mod operation_with_high_cost_in_loop;
mod operation_with_limits_in_loop;

pub(crate) fn rules() -> Vec<&'static dyn Rule> {
    vec![
        &operation_with_limits_in_loop::OperationWithLimitsInLoop,
        &avoid_debug_statements::AvoidDebugStatements,
        &eagerly_loaded_describe_sobject_result::EagerlyLoadedDescribeSObjectResult,
        &avoid_non_restrictive_queries::AvoidNonRestrictiveQueries,
        &operation_with_high_cost_in_loop::OperationWithHighCostInLoop,
    ]
}
