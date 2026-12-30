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
    let locker = &visitor.scanner.locker;
    let mut path = Vec::new();
    for node in nodes.iter() {
        let kind = node.kind();
        let (object, key) = match kind {
            AstKind::CallExpression(call) => {
                visitor.call(call);
                if let Expression::Identifier(id) = &call.callee {
                    if locker.blocked(id.name.as_str()) && unbound(id, &semantic) {
                        visitor
                            .hits
                            .push(super::locker::window_hit(call.span.start, &id.name));
                    }
                }
                continue;
            }
            AstKind::StaticMemberExpression(m) => (&m.object, Key::Name(m.property.name.as_str())),
            AstKind::ComputedMemberExpression(m) => (&m.object, key_of(&m.expression, &semantic)),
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
        let Some(root) = global_root(object, &mut path, &semantic, global_this) else {
            continue;
        };
        let pos = kind.span().start;
        let members = path.iter().rev().map(|key| key.identifier());
        match root {
            Key::Name("$A") if visitor.scanner.api => {
                if let Some(message) = invalid_member(members) {
                    visitor.hits.push((pos, API.0, message));
                }
            }
            Key::Name(name) | Key::Quoted(name) if locker.blocked(name) => {
                visitor.hits.push(super::locker::window_hit(pos, name));
            }
            Key::Name(name) => {
                if let Some(hit) = locker.validate(name, members, pos) {
                    visitor.hits.push(hit);
                }
            }
            _ => {}
        }
    }
}

#[derive(Clone, Copy)]
enum Key<'s> {
    Name(&'s str),
    Local(&'s str),
    Quoted(&'s str),
    Other,
}

impl<'s> Key<'s> {
    fn identifier(self) -> Option<&'s str> {
        if let Key::Name(name) | Key::Local(name) = self {
            Some(name)
        } else {
            None
        }
    }
}

fn key_of<'s>(expr: &'s Expression<'_>, semantic: &Semantic<'_>) -> Key<'s> {
    match expr {
        Expression::Identifier(id) if !unbound(id, semantic) => Key::Local(id.name.as_str()),
        Expression::Identifier(id) => Key::Name(id.name.as_str()),
        Expression::StringLiteral(s) => Key::Quoted(s.value.as_str()),
        _ => Key::Other,
    }
}

fn unbound(id: &IdentifierReference<'_>, semantic: &Semantic<'_>) -> bool {
    id.reference_id
        .get()
        .is_some_and(|r| semantic.scoping().get_reference(r).symbol_id().is_none())
}

// Collect keys from right to left without recursing on long chains.
fn global_root<'s>(
    mut object: &'s Expression<'_>,
    path: &mut Vec<Key<'s>>,
    semantic: &Semantic<'_>,
    global_this: bool,
) -> Option<Key<'s>> {
    loop {
        match object {
            Expression::StaticMemberExpression(m) => {
                path.push(Key::Name(m.property.name.as_str()));
                object = &m.object;
            }
            Expression::ComputedMemberExpression(m) => {
                path.push(key_of(&m.expression, semantic));
                object = &m.object;
            }

            Expression::Identifier(id) if id.name == "window" && unbound(id, semantic) => break,
            Expression::ThisExpression(_) if global_this => break,
            Expression::Identifier(id) if unbound(id, semantic) => {
                return Some(Key::Name(id.name.as_str()));
            }
            Expression::StringLiteral(s) => return Some(Key::Quoted(s.value.as_str())),
            _ => return None,
        }
    }
    path.pop()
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
