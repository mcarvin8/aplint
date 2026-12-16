use crate::rules::prelude::*;
use std::collections::{HashMap, HashSet};

#[derive(Default)]
pub(crate) struct Project {
    pub calls: HashMap<String, HashSet<(String, usize)>>,
    pub external: HashSet<String>,
    pub uncertain: HashSet<(String, usize)>,
    pub fields: HashSet<(String, String)>,
    parents: HashMap<String, Vec<String>>,
    interfaces: HashSet<String>,
    pub risky: HashSet<String>,
}

pub fn simple(s: &str) -> String {
    s.rsplit('.')
        .next()
        .unwrap_or(s)
        .trim()
        .to_ascii_lowercase()
}

pub fn arity(n: Node) -> usize {
    n.child_by_field_name("parameters").map_or(0, |p| {
        let mut c = p.walk();
        p.named_children(&mut c)
            .filter(|x| x.kind() == "formal_parameter")
            .count()
    })
}

impl Project {
    pub fn scan(&mut self, root: Node, ctx: &Ctx) {
        crate::visit(root, &mut |n| match n.k() {
            "class_declaration" | "interface_declaration" => {
                let Some(name) = name_of(n, ctx).map(simple) else {
                    return;
                };
                if n.kind() == "interface_declaration" {
                    self.interfaces.insert(name.clone());
                }
                let mut c = n.walk();
                for part in n.named_children(&mut c) {
                    match part.kind() {
                        "interfaces" | "extends_interfaces" | "superclass" => {
                            let list = part.named_child(0).unwrap_or(part);
                            let parents = self.parents.entry(name.clone()).or_default();
                            if list.kind() == "type_list" {
                                let mut cursor = list.walk();
                                parents.extend(
                                    list.named_children(&mut cursor)
                                        .filter(|x| !is_comment(*x))
                                        .map(|t| simple(ctx.text(t))),
                                );
                            } else {
                                parents.push(simple(ctx.text(list)));
                            }
                        }
                        "class_body" if has_modifier(n, "abstract", ctx) => {
                            let mut cursor = part.walk();
                            if part.named_children(&mut cursor).any(|m| {
                                if m.kind() != "method_declaration" {
                                    return false;
                                }
                                let method = name_of(m, ctx).unwrap_or_default();
                                (eq_ci(method, "hashCode") && arity(m) == 0)
                                    || (eq_ci(method, "equals")
                                        && arity(m) == 1
                                        && m.child_by_field_name("parameters")
                                            .and_then(|p| p.named_child(0))
                                            .and_then(|p| p.child_by_field_name("type"))
                                            .is_some_and(|t| eq_ci(ctx.text(t), "Object")))
                            }) {
                                self.risky.insert(name.clone());
                            }
                        }
                        _ => {}
                    }
                }
            }
            "method_invocation" | "field_access" => {
                let owner = || {
                    enclosing(n, &["class_declaration"])
                        .and_then(|c| name_of(c, ctx))
                        .map(simple)
                };
                let target = match n.child_by_field_name("object") {
                    None => owner(),
                    Some(o) if eq_ci(ctx.text(o), "this") => owner(),
                    Some(o) if o.kind() == "identifier" => {
                        let id = ctx.text(o);
                        Some(simple(find_var(n, id, ctx).map_or(id, |v| ctx.text(v.ty))))
                    }
                    Some(o) if o.kind() == "object_creation_expression" => {
                        o.child_by_field_name("type").map(|t| simple(ctx.text(t)))
                    }
                    _ => None,
                };
                if n.kind() == "field_access" {
                    if let (Some(class), Some(field)) = (target, n.child_by_field_name("field")) {
                        self.fields.insert((class, simple(ctx.text(field))));
                    }
                } else if let Some(method) = name_of(n, ctx) {
                    let sig = (simple(method), args(n).len());
                    if let Some(class) = target {
                        if n.child_by_field_name("object").is_some()
                            && owner().as_ref() != Some(&class)
                        {
                            self.external.insert(class.clone());
                        }
                        self.calls.entry(class).or_default().insert(sig);
                    } else {
                        self.uncertain.insert(sig);
                    }
                }
            }
            _ => {}
        });
    }

    pub fn merge(mut self, other: Self) -> Self {
        for (class, calls) in other.calls {
            self.calls.entry(class).or_default().extend(calls);
        }
        for (class, parents) in other.parents {
            self.parents.entry(class).or_default().extend(parents);
        }
        self.external.extend(other.external);
        self.uncertain.extend(other.uncertain);
        self.fields.extend(other.fields);
        self.interfaces.extend(other.interfaces);
        self.risky.extend(other.risky);
        self
    }

    // Follow implements and extends edges only after all packages are indexed.
    pub fn finish(&mut self) {
        let mut pending: Vec<_> = self.risky.drain().collect();
        let mut seen = HashSet::new();
        while let Some(name) = pending.pop() {
            if !seen.insert(name.clone()) {
                continue;
            }
            if self.interfaces.contains(&name) {
                self.risky.insert(name.clone());
            }
            if let Some(parents) = self.parents.get(&name) {
                pending.extend(parents.iter().cloned());
            }
        }
    }
}
