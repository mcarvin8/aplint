use crate::project::{arity, inline_accessors, simple};
use crate::rules::prelude::*;

pub struct UnusedMethod;

impl Rule for UnusedMethod {
    fn meta(&self) -> &'static Meta {
        &Meta {
            code: "AL310",
            name: "UnusedMethod",
            category: Category::Design,
            severity: Severity::Warning,
            description: "Remove unused methods in referenced Apex types. Production methods need non-test callers. Overload and inheritance resolution is approximate.",
            kinds: &["class_declaration", "interface_declaration"],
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
        let class = if !project.test_types.is_empty() && n.k() == "class_declaration" {
            top_level_class(n)
                .filter(|outer| *outer != n)
                .and_then(|outer| name_of(outer, ctx))
                .map(|outer| format!("{}.{}", simple(outer), class))
                .filter(|key| project.test_types.contains(key))
                .unwrap_or(class)
        } else {
            class
        };
        if !project.can_check(&class, n, ctx)
            || suppressed(n, ctx)
            || (n.k() == "interface_declaration" && has_modifier(n, "global", ctx))
        {
            return;
        }
        let controller = !project.controllers.is_empty()
            && top_level_class(n)
                .and_then(|t| name_of(t, ctx))
                .is_some_and(|name| project.controllers.contains(&simple(name)));
        let test = project.test_types.contains(&class);
        let tests = project.tests.get(&class);
        let calls = project.calls.get(&class);
        let mut cursor = body.walk();
        let mut unused = Vec::new();
        let mut properties = Vec::new();
        let mut used = project.types.contains(&class) || has_modifier(n, "global", ctx);
        // In an isolated class, internal references alone cannot establish
        // whether public methods have callers in other files.
        let mut check_public = !project.standalone || used;
        for m in body.named_children(&mut cursor) {
            if m.k() == "constructor_declaration" {
                check_constructor(m, ctx);
                continue;
            }
            if controller {
                continue;
            }
            if m.kind() == "field_declaration" {
                let exposed = annotation(m, "TestVisible", ctx).is_some()
                    || annotation(m, "AuraEnabled", ctx).is_some();
                check_public |= exposed;
                used |= exposed;
                let mut c = m.walk();
                let accessed = m
                    .named_children(&mut c)
                    .filter_map(|v| name_of(v, ctx))
                    .any(|f| project.fields.contains(&(class.clone(), simple(f))));
                if !test && !accessed && !exposed {
                    if let Some((id, list)) = inline_accessors(m) {
                        if project.check_properties(&class)
                            && !suppressed(m, ctx)
                            && !has_modifier(m, "global", ctx)
                            && annotation(m, "InvocableVariable", ctx).is_none()
                        {
                            properties.push((id, list));
                        }
                    }
                }
                used |= accessed;
                continue;
            }
            if m.kind() == "class_declaration" {
                used |= name_of(m, ctx).is_some_and(|id| project.types.contains(&simple(id)));
            }
            if m.kind() != "method_declaration" {
                continue;
            }
            let Some(name) = m.child_by_field_name("name") else {
                continue;
            };
            if m.child_by_field_name("body").is_none()
                && has_modifier(m, "abstract", ctx)
                && !["public", "protected", "global"]
                    .iter()
                    .any(|kw| has_modifier(m, kw, ctx))
            {
                return;
            }
            let sig = (simple(ctx.text(name)), arity(m));
            if ((calls.is_some_and(|set| set.contains(&sig))
                || (test && tests.is_some_and(|set| set.contains(&sig))))
                && project.matches_overload(&class, &sig, m, ctx))
                || project.external_parameter(m, ctx)
            {
                used = true;
                continue;
            }
            if matches!(sig.0.as_str(), "equals" | "hashcode" | "tostring") {
                continue;
            }
            let mut public = false;
            let mut skip = false;
            if let Some(mods) = modifiers(m) {
                let mut c = mods.walk();
                for item in mods.named_children(&mut c) {
                    let text = ctx.text(item);
                    if item.kind() == "annotation" {
                        let annotation = name_of(item, ctx).unwrap_or_default();
                        skip |= [
                            "istest",
                            "testsetup",
                            "testvisible",
                            "auraenabled",
                            "integrationtest",
                            "teardown",
                            "beforeclass",
                        ]
                        .iter()
                        .any(|a| eq_ci(annotation, a))
                            || unused_suppression(text);
                    } else if eq_ci(text, "public") {
                        public = true;
                        skip |= project.incomplete(&class);
                    } else if eq_ci(text, "protected") {
                        public = true;
                    } else {
                        skip |= ["global", "webservice", "testmethod"]
                            .iter()
                            .any(|kw| eq_ci(text, kw));
                    }
                }
            }
            if skip {
                let entry = test || !is_test_method(m, ctx);
                used |= entry;
                check_public |= entry;
            } else {
                unused.push((name, public));
            }
        }
        // Apex LS reports the entire type when none of its members are
        // referenced. A field read or internal call is enough to switch
        // to individual unused-member findings.
        if used {
            for (id, list) in properties {
                let mut c = list.walk();
                for accessor in list.named_children(&mut c).filter(|a| {
                    a.k() == "accessor_declaration"
                        && a.start_position().row == id.start_position().row
                }) {
                    let mut cursor = accessor.walk();
                    let kind = if accessor.children(&mut cursor).any(|t| t.kind() == "set") {
                        "setter"
                    } else {
                        "getter"
                    };
                    ctx.report(
                        accessor,
                        format!("The {kind} for property '{}' is unused", ctx.text(id)),
                    );
                }
            }
            for (name, public) in unused {
                if public && !check_public {
                    continue;
                }
                ctx.report(name, format!("Method '{}' is unused", ctx.text(name)));
            }
        }
    }
}

fn unused_suppression(text: &str) -> bool {
    let t = text.to_ascii_lowercase();
    t.starts_with("@suppresswarnings") && (t.contains("'unused'") || t.contains("'pmd'"))
}

fn suppressed(n: Node, ctx: &Ctx) -> bool {
    annotation(n, "SuppressWarnings", ctx).is_some_and(|a| unused_suppression(ctx.text(a)))
}

// PMD accepts any single-line Unused issue at the method's start line.
// Apex LS registers constructor parameters as local variables, including
// on Visualforce controllers where it skips member-level unused checks.
fn check_constructor(n: Node, ctx: &mut Ctx) {
    let (Some(params), Some(body), Some(name)) = (
        n.child_by_field_name("parameters"),
        n.child_by_field_name("body"),
        n.child_by_field_name("name"),
    ) else {
        return;
    };
    if suppressed(n, ctx) {
        return;
    }
    let mut c = params.walk();
    for p in params
        .named_children(&mut c)
        .filter(|p| p.k() == "formal_parameter")
    {
        let Some(id) = p.child_by_field_name("name") else {
            continue;
        };
        if id.start_position().row != name.start_position().row {
            continue;
        }
        let param = ctx.text(id);
        if !any_descendant(body, false, |v| {
            v.k() == "identifier" && eq_ci(ctx.text(v), param)
        }) {
            ctx.report(name, format!("Constructor parameter '{param}' is unused"));
        }
    }
}
