use crate::rules::prelude::*;

pub struct OperationWithLimitsInLoop;

/// `Class.method` calls (beyond DML/SOQL) that consume governor limits.
const LIMITED_CALLS: &[(&str, &[&str])] = &[
    (
        "Database",
        &[
            "insert",
            "insertasync",
            "insertimmediate",
            "update",
            "updateasync",
            "updateimmediate",
            "upsert",
            "delete",
            "deleteasync",
            "deleteimmediate",
            "undelete",
            "merge",
            "convertlead",
            "emptyrecyclebin",
            "query",
            "querywithbinds",
            "countquery",
            "countquerywithbinds",
            "getquerylocator",
            "getquerylocatorwithbinds",
            "executebatch",
        ],
    ),
    ("Approval", &["process", "lock", "unlock"]),
    ("Messaging", &["sendEmail"]),
    ("System", &["enqueueJob", "schedule", "scheduleBatch"]),
    ("EventBus", &["publish"]),
];

/// True if `n` runs once per loop iteration: inside a loop's body (or a
/// condition/update that is re-evaluated each iteration), within the same member.
/// The iterable of `for (x : [SELECT ...])` runs once and doesn't count.
fn inside_loop(n: Node) -> bool {
    let mut child = n;
    for p in ancestors(n) {
        let is = |field: &str| {
            p.child_by_field_name(field)
                .is_some_and(|f| f.id() == child.id())
        };
        match p.kind() {
            "enhanced_for_statement" if is("body") => return true,
            "for_statement" if is("body") || is("condition") || is("update") => return true,
            "while_statement" | "do_statement" if is("body") || is("condition") => return true,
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
            kinds: &["query_expression", "dml_expression", "method_invocation"],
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
            _ => {
                let Some((Some(obj), name)) = call(node, ctx) else {
                    return;
                };
                let limited = LIMITED_CALLS
                    .iter()
                    .any(|(o, ms)| eq_ci_ws(obj, o) && ms.iter().any(|m| eq_ci(m, name)));
                if !limited {
                    return;
                }
                "Governor-limited call"
            }
        };
        if inside_loop(node) {
            ctx.report(
                node,
                format!("{what} inside a loop; move it outside the loop and bulkify"),
            );
        }
    }
}
