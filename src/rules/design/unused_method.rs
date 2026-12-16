use crate::project::{arity, simple};
use crate::rules::prelude::*;

pub struct UnusedMethod;

impl Rule for UnusedMethod {
    fn meta(&self) -> &'static Meta {
        &Meta {
            code: "AL310",
            name: "UnusedMethod",
            category: Category::Design,
            severity: Severity::Warning,
            description: "Remove unused methods in referenced classes. Calls are matched by receiver, name and argument count.",
            kinds: &["class_declaration"],
        }
    }
    fn check(&self, n: Node, ctx: &mut Ctx) {
        let (Some(project), Some(body), Some(class)) = (
            ctx.project,
            n.child_by_field_name("body"),
            name_of(n, ctx).map(simple),
        ) else {
            return;
        };
        let calls = project.calls.get(&class);
        let mut cursor = body.walk();
        let mut unused = Vec::new();
        let mut used = false;
        let mut external = project.external.contains(&class);
        for m in body.named_children(&mut cursor) {
            if m.kind() == "field_declaration" {
                let mut c = m.walk();
                external |= m
                    .named_children(&mut c)
                    .filter_map(|v| name_of(v, ctx))
                    .any(|f| project.fields.contains(&(class.clone(), simple(f))));
                continue;
            }
            if m.kind() != "method_declaration" {
                continue;
            }
            let Some(name) = m.child_by_field_name("name") else {
                continue;
            };
            let sig = (simple(ctx.text(name)), arity(m));
            if calls.is_some_and(|set| set.contains(&sig)) {
                used = true;
                continue;
            }
            if project.uncertain.contains(&sig)
                || m.child_by_field_name("body").is_none()
                || matches!(sig.0.as_str(), "equals" | "hashcode" | "tostring")
                || ["global", "override", "webservice", "testmethod"]
                    .iter()
                    .any(|kw| has_modifier(m, kw, ctx))
                || (n.child_by_field_name("interfaces").is_some() && has_modifier(m, "public", ctx))
                || modifiers(m).is_some_and(|mods| {
                    let mut c = mods.walk();
                    mods.named_children(&mut c).any(|a| {
                        a.kind() == "annotation"
                            && !ctx
                                .text(a)
                                .to_ascii_lowercase()
                                .starts_with("@suppresswarnings")
                    })
                })
            {
                continue;
            }
            unused.push((
                name,
                has_modifier(m, "public", ctx) || has_modifier(m, "protected", ctx),
            ));
        }
        if used || external {
            for (name, public) in unused {
                if public && !external {
                    continue;
                }
                ctx.report(name, format!("Method '{}' is unused", ctx.text(name)));
            }
        }
    }
}
