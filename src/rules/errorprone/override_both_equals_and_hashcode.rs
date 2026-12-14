use crate::rules::prelude::*;

pub struct OverrideBothEqualsAndHashcode;

fn param_count(m: Node) -> usize {
    m.child_by_field_name("parameters").map_or(0, |p| {
        let mut c = p.walk();
        p.named_children(&mut c)
            .filter(|x| x.kind() == "formal_parameter")
            .count()
    })
}

impl Rule for OverrideBothEqualsAndHashcode {
    fn meta(&self) -> &'static Meta {
        &Meta {
            code: "AL408",
            name: "OverrideBothEqualsAndHashcode",
            category: Category::ErrorProne,
            severity: Severity::Error,
            description: "Overriding only one of equals/hashCode breaks Set and Map behavior.",
            kinds: &["class_declaration"],
        }
    }

    fn check(&self, node: Node, ctx: &mut Ctx) {
        let Some(body) = node.child_by_field_name("body") else {
            return;
        };
        let mut equals = None;
        let mut hash = None;
        let mut c = body.walk();
        for m in body
            .named_children(&mut c)
            .filter(|m| m.kind() == "method_declaration")
        {
            match name_of(m, ctx) {
                Some(n) if eq_ci(n, "equals") && param_count(m) == 1 => equals = Some(m),
                Some(n) if eq_ci(n, "hashCode") && param_count(m) == 0 => hash = Some(m),
                _ => {}
            }
        }
        let lone = match (equals, hash) {
            (Some(m), None) => Some((m, "equals() without hashCode()")),
            (None, Some(m)) => Some((m, "hashCode() without equals()")),
            _ => None,
        };
        if let Some((m, what)) = lone {
            let anchor = m.child_by_field_name("name").unwrap_or(m);
            ctx.report(anchor, format!("Class overrides {what}; override both"));
        }
    }
}
