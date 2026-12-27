//! Salesforce Code Analyzer rules shipped separately from upstream PMD.
use super::contains_ci;
use super::prelude::*;

fn controller(n: Node, ctx: &Ctx) -> bool {
    enclosing(n, &["method_declaration"]).is_some_and(|m| {
        has_modifier(m, "global", ctx)
            || [
                "AuraEnabled",
                "RemoteAction",
                "HttpPost",
                "HttpGet",
                "HttpPatch",
                "HttpDelete",
                "HttpPut",
                "InvocableMethod",
                "NamespaceAccessible",
            ]
            .iter()
            .any(|a| annotation(m, a, ctx).is_some())
    })
}

fn test_block(n: Node, ctx: &Ctx) -> bool {
    ancestors(n).any(|p| match p.kind() {
        "method_declaration" => is_test_method(p, ctx),
        "class_declaration" => {
            is_test_class(p, ctx)
                || p.child_by_field_name("interfaces")
                    .is_some_and(|i| contains_ci(ctx.text(i), "HttpCalloutMock"))
        }
        _ => false,
    })
}

fn secret_name(name: &str) -> bool {
    [
        "APIKEY",
        "API_KEY",
        "API-KEY",
        "PASSWORD",
        "PASSWD",
        "ENCRYPT",
        "TOKEN",
        "HASH",
        "SECRET",
        "SIGNATURE",
        "AUTHN",
        "AUTHZ",
        "OAUTH",
        "AUTHORIZATION",
        "AUTHENTICATION",
        "AUTHENTICATE",
        "BEARER",
        "CREDS",
        "CREDENTIAL",
        "CERT",
        "PRIVATE",
        "SYMMETRICKEY",
        "SYMMETRIC_KEY",
        "JWT",
        "SALT",
        "COOKIE",
        "SESSIONID",
        "SESSION_ID",
        "CREDITCARD",
        "CREDIT_CARD",
    ]
    .iter()
    .any(|key| contains_ci(name, key))
}

// Authentication scheme labels and algorithm names are not credentials.
fn literal(n: Node, ctx: &Ctx) -> bool {
    string_value(n, ctx).is_some_and(|value| {
        let v = value.trim();
        v.len() > 3
            && !contains_ci(v, "{!$Credential.")
            && ![
                "OAuth",
                "Bearer",
                "Authorization",
                "Basic",
                "AES128",
                "AES256",
                "AES192",
                "HMAC",
                "Code",
                "grant_type",
                "client_secret",
                "refresh_token",
                "API key",
                "/auth",
                "/login",
                "/oauth",
                "auth-token",
                "true",
                "false",
                "token",
            ]
            .iter()
            .any(|s| eq_ci(v, s))
    })
}

// PMD reports each literal fragment at the declaration or assignment.
// A literal passed directly into a method may instead be a lookup key.
fn report_credentials(n: Node, ctx: &mut Ctx) {
    let assignment = n.kind() == "assignment_expression";
    let Some(value) = n.child_by_field_name(if assignment { "right" } else { "value" }) else {
        return;
    };
    if !ctx.text(value).contains('\'') {
        return;
    }
    let Some(name) = n.child_by_field_name(if assignment { "left" } else { "name" }) else {
        return;
    };
    if !secret_name(ctx.text(name)) || test_block(n, ctx) {
        return;
    }
    if literal(value, ctx) {
        ctx.report(n, ctx.rule.unwrap().description);
    }
    for_each_descendant(value, false, |v| {
        if literal(v, ctx)
            && !v.parent().is_some_and(|p| {
                p.kind() == "argument_list"
                    && p.parent().is_some_and(|m| m.kind() == "method_invocation")
            })
        {
            ctx.report(n, ctx.rule.unwrap().description);
        }
    });
}

fn system_call(n: Node, ctx: &Ctx, names: &[&str]) -> bool {
    call(n, ctx).is_some_and(|(o, m)| {
        o.is_none_or(|o| eq_ci(o, "System")) && names.iter().any(|name| eq_ci(name, m))
    })
}
mod avoid_change_protection_unprotected;
mod avoid_get_instance_with_taint;
mod avoid_global_install_uninstall_handlers;
mod avoid_hardcoded_credentials_in_field_decls;
mod avoid_hardcoded_credentials_in_http_header;
mod avoid_hardcoded_credentials_in_set_password;
mod avoid_hardcoded_credentials_in_var_assign;
mod avoid_hardcoded_credentials_in_var_decls;
mod avoid_invalid_crud_content_distribution;
mod avoid_security_enforced_old_api_version;
mod avoid_unauthorized_api_session_id_in_apex;
mod avoid_unauthorized_get_session_id_in_apex;
mod avoid_unsafe_password_management_use;
pub(crate) fn rules() -> Vec<&'static dyn Rule> {
    vec![
        &avoid_change_protection_unprotected::AvoidChangeProtectionUnprotected,
        &avoid_get_instance_with_taint::AvoidGetInstanceWithTaint,
        &avoid_global_install_uninstall_handlers::AvoidGlobalInstallUninstallHandlers,
        &avoid_hardcoded_credentials_in_field_decls::AvoidHardcodedCredentialsInFieldDecls,
        &avoid_hardcoded_credentials_in_http_header::AvoidHardcodedCredentialsInHttpHeader,
        &avoid_hardcoded_credentials_in_set_password::AvoidHardcodedCredentialsInSetPassword,
        &avoid_hardcoded_credentials_in_var_assign::AvoidHardcodedCredentialsInVarAssign,
        &avoid_hardcoded_credentials_in_var_decls::AvoidHardcodedCredentialsInVarDecls,
        &avoid_invalid_crud_content_distribution::AvoidInvalidCrudContentDistribution,
        &avoid_security_enforced_old_api_version::AvoidSecurityEnforcedOldApiVersion,
        &avoid_unauthorized_api_session_id_in_apex::AvoidUnauthorizedApiSessionIdInApex,
        &avoid_unauthorized_get_session_id_in_apex::AvoidUnauthorizedGetSessionIdInApex,
        &avoid_unsafe_password_management_use::AvoidUnsafePasswordManagementUse,
    ]
}
