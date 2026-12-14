use crate::rules::prelude::*;

pub struct OverrideBothEqualsAndHashcode;

fn params(m: Node) -> Vec<Node> {
    m.child_by_field_name("parameters").map_or(vec![], |p| {
        let mut c = p.walk();
        p.named_children(&mut c)
            .filter(|x| x.kind() == "formal_parameter")
            .collect()
    })
}

/// `equals(Object)`: an `equals` taking another type is an overload, not an override.
fn is_equals(m: Node, name: &str, ctx: &Ctx) -> bool {
    eq_ci(name, "equals")
        && matches!(params(m).as_slice(), [p] if p.child_by_field_name("type").is_some_and(|t| eq_ci(ctx.text(t), "Object")))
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
                Some(n) if equals.is_none() && is_equals(m, n, ctx) => equals = Some(m),
                Some(n) if hash.is_none() && eq_ci(n, "hashCode") && params(m).is_empty() => {
                    hash = Some(m)
                }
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
