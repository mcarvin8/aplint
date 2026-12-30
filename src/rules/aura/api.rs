//! Validate the outermost member expression against the pinned Aura API.
use super::{API, Visitor, registry};
use oxc_ast::{
    AstKind,
    ast::{Expression, IdentifierReference, Program},
};
use oxc_semantic::{Semantic, SemanticBuilder};
use oxc_span::GetSpan;

pub(super) fn scan(program: &Program<'_>, visitor: &mut Visitor<'_>) {
    let semantic = SemanticBuilder::new()
        .with_build_jsdoc(false)
        .build(program)
        .semantic;
    let nodes = semantic.nodes();
    let mut path = Vec::new();
    for node in nodes.iter() {
        let kind = node.kind();
        let (object, key) = match kind {
            AstKind::CallExpression(call) => {
                visitor.call(call);
                continue;
            }
            AstKind::StaticMemberExpression(m) => (&m.object, Some(m.property.name.as_str())),
            AstKind::ComputedMemberExpression(m) => (&m.object, identifier(&m.expression)),
            _ => continue,
        };
        if matches!(
            nodes.parent_kind(node.id()),
            Some(
                AstKind::StaticMemberExpression(_)
                    | AstKind::ComputedMemberExpression(_)
                    | AstKind::PrivateFieldExpression(_)
            )
        ) {
            continue;
        }
        path.clear();
        path.push(key);
        let global_this = node.scope_id() == semantic.scoping().root_scope_id();
        if aura_root(object, &mut path, &semantic, global_this) {
            if let Some(message) = invalid_member(path.iter().rev().copied()) {
                visitor.hits.push((kind.span().start, API.0, message));
            }
        }
    }
}

fn identifier<'s>(expr: &'s Expression<'_>) -> Option<&'s str> {
    match expr {
        Expression::Identifier(id) => Some(id.name.as_str()),
        _ => None,
    }
}

fn unbound(id: &IdentifierReference<'_>, semantic: &Semantic<'_>) -> bool {
    id.reference_id
        .get()
        .is_some_and(|r| semantic.scoping().get_reference(r).symbol_id().is_none())
}

// Collect keys from right to left without recursing on long chains.
fn aura_root<'s>(
    mut object: &'s Expression<'_>,
    path: &mut Vec<Option<&'s str>>,
    semantic: &Semantic<'_>,
    global_this: bool,
) -> bool {
    loop {
        match object {
            Expression::StaticMemberExpression(m) => {
                path.push(Some(m.property.name.as_str()));
                object = &m.object;
            }
            Expression::ComputedMemberExpression(m) => {
                path.push(identifier(&m.expression));
                object = &m.object;
            }
            Expression::Identifier(id) if id.name == "$A" => return unbound(id, semantic),
            Expression::Identifier(id) if id.name == "window" && unbound(id, semantic) => break,
            Expression::ThisExpression(_) if global_this => break,
            _ => return false,
        }
    }
    path.pop() == Some(Some("$A"))
}

fn invalid_member<'s>(path: impl Iterator<Item = Option<&'s str>>) -> Option<String> {
    let mut service = "";
    let mut method = false;
    for key in path {
        let Some(name) = key else {
            return Some("Use dot notation for Aura API members.".into());
        };
        if method {
            if matches!(name, "apply" | "call") {
                return None;
            }
        } else if service.is_empty() && registry::service(name) {
            service = name;
            continue;
        } else if registry::method(service, name) {
            method = true;
            continue;
        }
        return Some(format!("Unknown Aura API member '{name}'."));
    }
    None
}
