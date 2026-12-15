use crate::rules::prelude::*;

pub struct OperationWithLimitsInLoop;

/// Limited `Class.method` calls beyond DML and SOQL, as in PMD; `*` means any
/// method of the class. `EventBus.publish` is ours: it counts as DML.
const LIMITED_CALLS: &[(&str, &[&str])] = &[
    ("Database", &["*"]),
    ("Approval", &["*"]),
    (
        "Messaging",
        &[
            "renderEmailTemplate",
            "renderStoredEmailTemplate",
            "sendEmail",
        ],
    ),
    ("System", &["enqueueJob", "schedule", "scheduleBatch"]),
    ("EventBus", &["publish"]),
];

/// True if `n` runs once per loop iteration, as PMD decides it: anywhere in a
/// `for (;;)`, `while` or `do` loop, but only in the body of a `for (x : xs)`
/// (its iterable runs once).
pub(super) fn inside_loop(n: Node) -> bool {
    let mut child = n;
    for p in ancestors(n) {
        match p.kind() {
            "enhanced_for_statement"
                if p.child_by_field_name("body")
                    .is_some_and(|b| b.id() == child.id()) =>
            {
                return true;
            }
            "for_statement" | "while_statement" | "do_statement" => return true,
            "method_declaration" | "constructor_declaration" | "class_body" | "trigger_body" => {
                return false;
            }
            _ => {}
        }
        child = p;
    }
    false
}

impl Rule for OperationWithLimitsInLoop {
    fn meta(&self) -> &'static Meta {
        &Meta {
            code: "AL501",
            name: "OperationWithLimitsInLoop",
            category: Category::Performance,
            severity: Severity::Error,
            description: "SOQL, SOSL, DML and other limited operations inside loops quickly hit governor limits. Bulkify instead.",
            kinds: &[
                "query_expression",
                "dml_expression",
                "method_invocation",
                "run_as_statement",
            ],
        }
    }

    fn check(&self, node: Node, ctx: &mut Ctx) {
        let what = match node.kind() {
            "query_expression" => {
                let is_sosl = node
                    .named_child(0)
                    .is_some_and(|c| c.kind() == "sosl_query_body");
                if is_sosl { "SOSL query" } else { "SOQL query" }
            }
            "dml_expression" => "DML statement",
            "run_as_statement" => "System.runAs block",
            _ => {
                // PMD matches a single-name class: `Database.x`, not `System.Database.x`.
                let Some(obj) = node
                    .child_by_field_name("object")
                    .filter(|o| o.kind() == "identifier")
                else {
                    return;
                };
                let (obj, name) = (ctx.text(obj), call(node, ctx).map_or("", |(_, m)| m));
                let limited = LIMITED_CALLS
                    .iter()
                    .any(|(o, ms)| eq_ci(obj, o) && ms.iter().any(|m| *m == "*" || eq_ci(m, name)));
                if !limited {
                    return;
                }
                "Governor-limited call"
            }
        };
        // Like PMD: `return <operation>;` leaves the loop, so it runs once.
        let returned = node
            .parent()
            .is_some_and(|p| p.kind() == "return_statement");
        if !returned && inside_loop(node) {
            ctx.report(
                node,
                format!("{what} inside a loop; move it outside the loop and bulkify"),
            );
        }
    }
}
