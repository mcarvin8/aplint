use crate::rules::prelude::*;

pub struct QueueableWithoutFinalizer;

impl Rule for QueueableWithoutFinalizer {
    fn meta(&self) -> &'static Meta {
        &Meta {
            code: "AL112",
            name: "QueueableWithoutFinalizer",
            category: Category::BestPractices,
            severity: Severity::Info,
            description: "A Queueable's `execute` should attach a finalizer with \
                          `System.attachFinalizer` to handle failures.",
            kinds: &["class_declaration"],
        }
    }

    fn check(&self, node: Node, ctx: &mut Ctx) {
        if !crate::rules::contains_ci(ctx.src, "queueable") {
            return;
        }
        // PMD matches the interface name exactly: `System.Queueable` doesn't count.
        let queueable = node.child_by_field_name("interfaces").is_some_and(|i| {
            let mut found = false;
            for_each_descendant(i, false, |t| {
                if t.kind() == "type_identifier"
                    && t.parent().is_some_and(|p| p.kind() == "type_list")
                    && eq_ci(ctx.text(t), "queueable")
                {
                    found = true;
                }
            });
            found
        });
        let Some(body) = node.child_by_field_name("body").filter(|_| queueable) else {
            return;
        };
        let mut c = body.walk();
        for m in body.named_children(&mut c) {
            if m.kind() != "method_declaration"
                || !m
                    .child_by_field_name("name")
                    .is_some_and(|n| eq_ci(ctx.text(n), "execute"))
            {
                continue;
            }
            let Some(params) = m.child_by_field_name("parameters") else {
                continue;
            };
            let mut pc = params.walk();
            let params: Vec<Node> = params
                .named_children(&mut pc)
                .filter(|p| p.kind() == "formal_parameter")
                .collect();
            let [param] = params[..] else {
                continue;
            };
            if !param
                .child_by_field_name("type")
                .is_some_and(|t| eq_ci(ctx.text(t), "queueablecontext"))
            {
                continue;
            }
            let attaches = m.child_by_field_name("body").is_some_and(|b| {
                any_descendant(b, false, |n| {
                    n.kind() == "method_invocation"
                        && is_call(n, ctx, "System", &["attachFinalizer"])
                })
            });
            if !attaches && let Some(name) = m.child_by_field_name("name") {
                ctx.report(name, "This Queueable doesn't attach a Finalizer");
            }
        }
    }
}
