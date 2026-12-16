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
    // Only type declarations can contribute hierarchy edges. Skip method bodies.
    pub fn hierarchy(&mut self, root: Node, ctx: &Ctx) {
        let mut c = root.walk();
        for n in root.named_children(&mut c) {
            if !matches!(
                n.k(),
                "class_declaration" | "interface_declaration" | "enum_declaration"
            ) {
                continue;
            }
            if let Some(body) = n.child_by_field_name("body") {
                self.hierarchy(body, ctx);
            }
            self.record_type(n, ctx);
        }
    }

    fn record_type(&mut self, n: Node, ctx: &Ctx) {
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

// Preorder traversal lets us expire bindings by source range instead of walking
// ancestors and searching the method body again for each receiver.
#[derive(Default)]
pub(crate) struct References<'a> {
    classes: Vec<(usize, &'a str)>,
    scopes: Vec<(usize, usize)>,
    bindings: Vec<(&'a str, &'a str)>,
}

impl<'a> References<'a> {
    fn bind(&mut self, n: Node, ctx: &Ctx<'a, '_>) {
        let Some(ty) = n.child_by_field_name("type").map(|t| ctx.text(t)) else {
            return;
        };
        if let Some(id) = name_of(n, ctx) {
            self.bindings.push((id, ty));
        } else {
            let mut c = n.walk();
            for d in n
                .named_children(&mut c)
                .filter(|d| d.k() == "variable_declarator")
            {
                if let Some(id) = name_of(d, ctx) {
                    self.bindings.push((id, ty));
                }
            }
        }
    }

    pub fn record(&mut self, n: Node, ctx: &Ctx<'a, '_>, index: &mut Project) {
        let kind = n.k();
        if !matches!(
            kind,
            "class_declaration"
                | "method_declaration"
                | "constructor_declaration"
                | "block"
                | "for_statement"
                | "enhanced_for_statement"
                | "formal_parameter"
                | "local_variable_declaration"
                | "field_access"
                | "method_invocation"
        ) {
            return;
        }
        let start = n.start_byte();
        while self.scopes.last().is_some_and(|&(end, _)| end <= start) {
            let (_, size) = self.scopes.pop().unwrap();
            self.bindings.truncate(size);
        }
        while self.classes.last().is_some_and(|&(end, _)| end <= start) {
            self.classes.pop();
        }
        match kind {
            "class_declaration" => {
                self.scopes.push((n.end_byte(), self.bindings.len()));
                if let Some(name) = name_of(n, ctx) {
                    self.classes.push((n.end_byte(), name));
                }
                if let Some(body) = n.child_by_field_name("body") {
                    let mut c = body.walk();
                    for f in body
                        .named_children(&mut c)
                        .filter(|x| x.k() == "field_declaration")
                    {
                        self.bind(f, ctx);
                    }
                }
            }
            "method_declaration"
            | "constructor_declaration"
            | "block"
            | "for_statement"
            | "enhanced_for_statement" => {
                self.scopes.push((n.end_byte(), self.bindings.len()));
                if kind == "enhanced_for_statement" {
                    self.bind(n, ctx);
                }
            }
            "formal_parameter" | "local_variable_declaration" => self.bind(n, ctx),
            _ => {
                let owner = self.classes.last().map(|&(_, name)| name);
                let target = match n.child_by_field_name("object") {
                    None => owner,
                    Some(o) if eq_ci(ctx.text(o), "this") => owner,
                    Some(o) if o.k() == "identifier" => {
                        let id = ctx.text(o);
                        Some(
                            self.bindings
                                .iter()
                                .rev()
                                .find(|(name, _)| eq_ci(name, id))
                                .map_or(id, |&(_, ty)| ty),
                        )
                    }
                    Some(o) if o.k() == "object_creation_expression" => {
                        o.child_by_field_name("type").map(|t| ctx.text(t))
                    }
                    _ => None,
                };
                if kind == "field_access" {
                    if let (Some(class), Some(field)) = (target, n.child_by_field_name("field")) {
                        index
                            .fields
                            .insert((simple(class), simple(ctx.text(field))));
                    }
                } else if let Some(method) = name_of(n, ctx) {
                    let count = n.child_by_field_name("arguments").map_or(0, |args| {
                        let mut c = args.walk();
                        args.named_children(&mut c)
                            .filter(|x| !is_comment(*x))
                            .count()
                    });
                    let sig = (simple(method), count);
                    if let Some(class) = target {
                        let class = simple(class);
                        if !owner.is_some_and(|o| eq_ci(o, &class)) {
                            index.external.insert(class.clone());
                        }
                        index.calls.entry(class).or_default().insert(sig);
                    } else {
                        index.uncertain.insert(sig);
                    }
                }
            }
        }
    }
}
