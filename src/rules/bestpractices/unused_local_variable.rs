use crate::rules::prelude::*;

pub struct UnusedLocalVariable;

/// True if identifier `id` is a real reference to a variable (not a field
/// access member, method name, or a SOQL field outside a `:bind`).
fn is_reference(id: Node) -> bool {
    if let Some(p) = id.parent() {
        let field_member = p.kind() == "field_access"
            && p.child_by_field_name("field")
                .is_some_and(|f| f.id() == id.id());
        let method_name = p.kind() == "method_invocation"
            && p.child_by_field_name("name")
                .is_some_and(|f| f.id() == id.id());
        if field_member || method_name {
            return false;
        }
    }
    for a in ancestors(id) {
        match a.kind() {
            "bound_apex_expression" => return true,
            "query_expression" => return false,
            "block" | "method_declaration" | "constructor_declaration" => return true,
            _ => {}
        }
    }
    true
}

/// `:name` bind inside a dynamic SOQL string literal.
fn bound_in_string(lit: &str, name: &str) -> bool {
    let lower = lit.to_ascii_lowercase();
    let name = name.to_ascii_lowercase();
    lower.match_indices(':').any(|(i, _)| {
        let rest = lower[i + 1..].trim_start();
        rest.starts_with(&name)
            && !rest[name.len()..]
                .chars()
                .next()
                .is_some_and(|c| c.is_ascii_alphanumeric() || c == '_')
    })
}

impl Rule for UnusedLocalVariable {
    fn meta(&self) -> &'static Meta {
        &Meta {
            code: "AL108",
            name: "UnusedLocalVariable",
            category: Category::BestPractices,
            severity: Severity::Warning,
            description: "Local variables that are never used are dead code.",
            kinds: &["local_variable_declaration"],
        }
    }

    fn check(&self, node: Node, ctx: &mut Ctx) {
        let Some(scope) = node.parent() else {
            return;
        };
        let mut c = node.walk();
        let decls: Vec<Node> = node.children_by_field_name("declarator", &mut c).collect();
        for d in decls {
            let Some(name_node) = d.child_by_field_name("name") else {
                continue;
            };
            let name = ctx.text(name_node);
            let used = any_descendant(scope, true, |n| match n.kind() {
                "identifier" => {
                    n.id() != name_node.id() && eq_ci(ctx.text(n), name) && is_reference(n)
                }
                "string_literal" => bound_in_string(ctx.text(n), name),
                _ => false,
            });
            if !used {
                ctx.report(name_node, format!("Local variable '{name}' is never used"));
            }
        }
    }
}
