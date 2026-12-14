//! PMD category `security` (codes `AL6xx`).

use super::Rule;

mod apex_bad_crypto;
mod apex_crud_violation;
mod apex_dangerous_methods;

pub(crate) use apex_crud_violation::CrudState;
mod apex_insecure_endpoint;
mod apex_sharing_violations;
mod apex_soql_injection;
mod apex_suggest_using_named_cred;

pub(crate) fn rules() -> Vec<&'static dyn Rule> {
    vec![
        &apex_soql_injection::ApexSOQLInjection,
        &apex_sharing_violations::ApexSharingViolations,
        &apex_insecure_endpoint::ApexInsecureEndpoint,
        &apex_suggest_using_named_cred::ApexSuggestUsingNamedCred,
        &apex_bad_crypto::ApexBadCrypto,
        &apex_dangerous_methods::ApexDangerousMethods,
        &apex_crud_violation::ApexCRUDViolation,
    ]
}
