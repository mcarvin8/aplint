//! Browser globals and immediate template child access.
use oxc_ast::{
    AstKind,
    ast::{BindingPatternKind, Expression, ObjectPattern, PropertyKey},
};
use oxc_semantic::Semantic;

pub(super) fn global(expr: &Expression<'_>, name: &str, semantic: &Semantic<'_>) -> bool {
    let Expression::Identifier(id) = expr else {
        return false;
    };
    id.name == name
        && id.reference_id.get().is_some_and(|reference| {
            semantic
                .scoping()
                .get_reference(reference)
                .symbol_id()
                .is_none()
        })
}

fn restricted(name: &str) -> bool {
    matches!(name, "setTimeout" | "setInterval" | "requestAnimationFrame")
}

pub(super) fn timer(callee: &Expression<'_>, semantic: &Semantic<'_>) -> bool {
    let (object, name) = match callee {
        Expression::Identifier(id) => {
            return restricted(&id.name) && global(callee, &id.name, semantic);
        }
        Expression::StaticMemberExpression(m) => (&m.object, m.property.name.as_str()),
        Expression::ComputedMemberExpression(m) => {
            let name = match &m.expression {
                Expression::Identifier(id) => id.name.as_str(),
                Expression::StringLiteral(s) => s.value.as_str(),
                _ => return false,
            };
            (&m.object, name)
        }
        _ => return false,
    };
    restricted(name) && global(object, "window", semantic)
}

fn template(expr: &Expression<'_>) -> bool {
    matches!(expr,Expression::StaticMemberExpression(m) if matches!(m.object, Expression::ThisExpression(_)) && m.property.name=="template")
}

fn child(name: &str) -> bool {
    matches!(
        name,
        "children"
            | "childNodes"
            | "firstChild"
            | "firstElementChild"
            | "lastChild"
            | "lastElementChild"
    )
}

fn key_name<'a>(key: &'a PropertyKey<'_>) -> Option<&'a str> {
    match key {
        PropertyKey::StaticIdentifier(id) => Some(id.name.as_str()),
        PropertyKey::Identifier(id) => Some(id.name.as_str()),
        _ => None,
    }
}

// The plugin reports just the first restricted property per destructuring pattern.
fn first_child(pattern: &ObjectPattern<'_>) -> Option<u32> {
    pattern
        .properties
        .iter()
        .find(|p| key_name(&p.key).is_some_and(child))
        .map(|p| p.span.start)
}

pub(super) fn template_child(kind: AstKind<'_>) -> Option<u32> {
    match kind {
        AstKind::StaticMemberExpression(m) if child(&m.property.name) && template(&m.object) => {
            Some(m.property.span.start)
        }
        AstKind::ComputedMemberExpression(m) if template(&m.object) => match &m.expression {
            Expression::Identifier(id) if child(&id.name) => Some(id.span.start),
            _ => None,
        },
        AstKind::VariableDeclarator(d) => {
            let BindingPatternKind::ObjectPattern(obj) = &d.id.kind else {
                return None;
            };
            match d.init.as_ref()? {
                Expression::ThisExpression(_) => obj.properties.iter().find_map(|p| {
                    if key_name(&p.key) != Some("template") {
                        return None;
                    }
                    let BindingPatternKind::ObjectPattern(inner) = &p.value.kind else {
                        return None;
                    };
                    first_child(inner)
                }),
                init if template(init) => first_child(obj),
                _ => None,
            }
        }
        _ => None,
    }
}
