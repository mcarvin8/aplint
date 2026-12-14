use crate::rules::prelude::*;

pub struct ApexDangerousMethods;

/// PMD's sensitive-name pattern: `(?i).*(pass|pwd|crypt|auth|session|token|saml)(?!id|user).*`.
fn is_sensitive(name: &str) -> bool {
    let lower = name.to_ascii_lowercase();
    ["pass", "pwd", "crypt", "auth", "session", "token", "saml"]
        .iter()
        .any(|kw| {
            lower.match_indices(kw).any(|(i, _)| {
                let rest = &lower[i + kw.len()..];
                !rest.starts_with("id") && !rest.starts_with("user")
            })
        })
}

impl Rule for ApexDangerousMethods {
    fn meta(&self) -> &'static Meta {
        &Meta {
            code: "AL606",
            name: "ApexDangerousMethods",
            category: Category::Security,
            severity: Severity::Error,
            description: "Disabling CRUD checks or logging secrets exposes data.",
            kinds: &["method_invocation"],
        }
    }

    fn check(&self, node: Node, ctx: &mut Ctx) {
        if is_call(node, ctx, "Configuration", &["disableTriggerCRUDSecurity"]) {
            ctx.report(
                node,
                "Configuration.disableTriggerCRUDSecurity() disables CRUD security",
            );
            return;
        }
        if !is_call(node, ctx, "System", &["debug"]) {
            return;
        }
        let Some(list) = node.child_by_field_name("arguments") else {
            return;
        };
        let mut leaked = None;
        any_descendant(list, true, |n| {
            if n.kind() == "identifier" && is_sensitive(ctx.text(n)) {
                leaked = Some(ctx.text(n));
            }
            leaked.is_some()
        });
        if let Some(var) = leaked {
            ctx.report(
                node,
                format!("System.debug may log sensitive data ('{var}')"),
            );
        }
    }
}

#[cfg(test)]
mod tests {
    use super::is_sensitive;
    #[test]
    fn sensitive_names() {
        assert!(is_sensitive("password"));
        assert!(is_sensitive("sessionToken"));
        assert!(is_sensitive("authHeader"));
        assert!(!is_sensitive("sessionId"));
        assert!(!is_sensitive("authUser"));
        assert!(!is_sensitive("account"));
    }
}
