//! PMD category `security` (codes `AL6xx`).

use super::Rule;

mod apex_bad_crypto;
mod apex_crud_violation;
mod apex_dangerous_methods;

pub(crate) use apex_crud_violation::CrudState;
mod apex_insecure_endpoint;
mod apex_open_redirect;
mod apex_sharing_violations;
mod apex_soql_injection;
mod apex_suggest_using_named_cred;
mod apex_xss_from_escape_false;
mod apex_xss_from_url_param;
mod pmd_ast;

pub(crate) fn rules() -> Vec<&'static dyn Rule> {
    vec![
        &apex_soql_injection::ApexSOQLInjection,
        &apex_sharing_violations::ApexSharingViolations,
        &apex_insecure_endpoint::ApexInsecureEndpoint,
        &apex_suggest_using_named_cred::ApexSuggestUsingNamedCred,
        &apex_bad_crypto::ApexBadCrypto,
        &apex_dangerous_methods::ApexDangerousMethods,
        &apex_crud_violation::ApexCRUDViolation,
        &apex_xss_from_escape_false::ApexXSSFromEscapeFalse,
        &apex_open_redirect::ApexOpenRedirect,
        &apex_xss_from_url_param::ApexXSSFromURLParam,
    ]
}
