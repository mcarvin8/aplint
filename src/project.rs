use crate::rules::prelude::*;
use std::collections::{HashMap, HashSet};

type Signature = (String, usize);
type ArgTypes = Vec<String>;
type Overloads = HashMap<(String, Signature), HashSet<ArgTypes>>;
type Calls = HashMap<String, HashSet<Signature>>;

#[derive(Default)]
pub(crate) struct Project {
    pub calls: Calls,
    pub tests: Calls,
    declared: Calls,
    overloads: Overloads,
    arguments: Overloads,
    platform: HashMap<String, HashSet<String>>,
    pub test_types: HashSet<String>,
    returns: HashMap<String, HashSet<String>>,
    chains: Vec<(bool, String, Signature)>,
    pub controllers: HashSet<String>,
    pub types: HashSet<String>,
    incomplete: HashSet<String>,
    pub external: HashSet<String>,
    pub fields: HashSet<(String, String)>,
    parents: HashMap<String, Vec<String>>,
    interfaces: HashSet<String>,
    pub risky: HashSet<String>,
}

fn normalized(ty: &str) -> String {
    ty.to_ascii_lowercase()
        .replace(char::is_whitespace, "")
        .replace("schema.", "")
        .replace("system.", "")
}

fn parameters(n: Node, ctx: &Ctx) -> ArgTypes {
    let Some(p) = n.child_by_field_name("parameters") else {
        return Vec::new();
    };
    let mut c = p.walk();
    p.named_children(&mut c)
        .filter(|t| t.k() == "formal_parameter")
        .filter_map(|t| t.child_by_field_name("type"))
        .map(|ty| normalized(ctx.text(ty)))
        .collect()
}

// Preserve explicit platform namespaces even when a local class shadows the name.
fn parent_type(text: &str) -> String {
    let base = text
        .split('<')
        .next()
        .unwrap_or(text)
        .trim()
        .to_ascii_lowercase();
    if base.starts_with("system.") || base.starts_with("database.") {
        base
    } else {
        simple(&base)
    }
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
    pub fn platform_method(&self, class: &str, method: &str) -> bool {
        self.incomplete.contains(class)
            || self
                .platform
                .get(class)
                .is_some_and(|ms| ms.contains(method))
    }

    // Prefer exact parameter types, then assignable base types. Keep all
    // tied candidates when Apex expressions don't give enough information.
    fn match_score(&self, param: &str, arg: &str) -> usize {
        if arg.is_empty() {
            return 0;
        }
        if param == arg {
            return 2;
        }
        if !self.parents.contains_key(arg) {
            return 0;
        }
        let mut pending = vec![arg];
        let mut seen = HashSet::new();
        while let Some(ty) = pending.pop() {
            if !seen.insert(ty) {
                continue;
            }
            if let Some(parents) = self.parents.get(ty) {
                for parent in parents {
                    if parent == param {
                        return 1;
                    }
                    pending.push(parent);
                }
            }
        }
        0
    }

    fn resolve_overloads(&mut self) {
        for (key, args) in std::mem::take(&mut self.arguments) {
            let Some(options) = self.overloads.get(&key).filter(|s| s.len() > 1) else {
                continue;
            };
            let mut selected = HashSet::new();
            for call in args {
                let scores: Vec<_> = options
                    .iter()
                    .map(|params| {
                        let score: usize = params
                            .iter()
                            .zip(&call)
                            .map(|(p, a)| self.match_score(p, a))
                            .sum();
                        (params, score)
                    })
                    .collect();
                let best = scores.iter().map(|(_, s)| *s).max().unwrap_or_default();
                selected.extend(
                    scores
                        .into_iter()
                        .filter(|(_, s)| *s == best)
                        .map(|(p, _)| p.clone()),
                );
            }
            self.arguments.insert(key, selected);
        }
    }

    pub fn matches_overload(&self, class: &str, sig: &Signature, m: Node, ctx: &Ctx) -> bool {
        self.arguments.is_empty()
            || self
                .arguments
                .get(&(class.to_owned(), sig.clone()))
                .is_none_or(|selected| selected.contains(&parameters(m, ctx)))
    }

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
                                .map(|t| parent_type(ctx.text(t))),
                        );
                    } else {
                        parents.push(parent_type(ctx.text(list)));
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
        for (class, calls) in other.tests {
            self.tests.entry(class).or_default().extend(calls);
        }
        for (class, methods) in other.declared {
            self.declared.entry(class).or_default().extend(methods);
        }
        for (k, v) in other.arguments {
            self.arguments.entry(k).or_default().extend(v);
        }
        for (k, v) in other.overloads {
            self.overloads.entry(k).or_default().extend(v);
        }
        self.test_types.extend(other.test_types);
        self.chains.extend(other.chains);
        for (name, types) in other.returns {
            self.returns.entry(name).or_default().extend(types);
        }
        self.types.extend(other.types);
        self.external.extend(other.external);

        self.fields.extend(other.fields);
        self.interfaces.extend(other.interfaces);
        self.risky.extend(other.risky);
        self
    }

    // Dispatch from an implementation to its base declaration, then from
    // the base to overriding methods. Never propagate unrelated overloads
    // across sibling classes just because they have the same parent.
    pub fn resolve(&mut self) {
        self.resolve_overloads();
        self.resolve_chains();
        self.resolve_inheritance();
    }

    // Restrict chained calls to types returned by the preceding member.
    fn resolve_chains(&mut self) {
        for (test, member, sig) in self.chains.drain(..) {
            let Some(types) = self.returns.get(&member) else {
                continue;
            };
            let calls = if test {
                &mut self.tests
            } else {
                &mut self.calls
            };
            for ty in types {
                if self
                    .declared
                    .get(ty)
                    .is_some_and(|methods| methods.contains(&sig))
                {
                    calls.entry(ty.clone()).or_default().insert(sig.clone());
                    self.external.insert(ty.clone());
                }
            }
        }
    }

    fn resolve_inheritance(&mut self) {
        if self.parents.is_empty() {
            return;
        }
        let mut children: HashMap<String, Vec<String>> = HashMap::new();
        for (child, parents) in &self.parents {
            for parent in parents {
                if !self.declared.contains_key(parent) {
                    let methods: &[&str] = match simple(parent).as_str() {
                        "stubprovider" => &["handlemethodcall"],
                        "comparable" => &["compareto"],
                        "httpcalloutmock" | "webservicemock" => &["respond", "doinvoke"],
                        "queueable" | "schedulable" | "finalizer" => &["execute"],
                        "batchable" => &["start", "execute", "finish"],
                        "stateful" | "allowscallouts" | "raisesplatformevents" => &[],
                        "iterable" => &["iterator"],
                        "iterator" => &["hasnext", "next"],
                        _ => {
                            self.incomplete.insert(child.clone());
                            continue;
                        }
                    };
                    self.platform
                        .entry(child.clone())
                        .or_default()
                        .extend(methods.iter().map(|s| s.to_string()));
                    continue;
                }
                children
                    .entry(parent.clone())
                    .or_default()
                    .push(child.clone());
            }
        }
        // An implementation can inherit a platform callback from its base.
        let mut pending: Vec<_> = self.platform.keys().cloned().collect();
        while let Some(base) = pending.pop() {
            let Some(subtypes) = children.get(&base) else {
                continue;
            };
            let callbacks = self.platform[&base].clone();
            for subtype in subtypes {
                let methods = self.platform.entry(subtype.clone()).or_default();
                let before = methods.len();
                methods.extend(callbacks.iter().cloned());
                if methods.len() != before {
                    pending.push(subtype.clone());
                }
            }
        }
        for calls in [&mut self.calls, &mut self.tests] {
            let mut queue: Vec<_> = calls
                .iter()
                .filter(|(c, _)| self.parents.contains_key(*c) || children.contains_key(*c))
                .flat_map(|(c, sigs)| sigs.iter().map(|sig| (c.clone(), sig.clone())))
                .collect();
            let mut seen = HashSet::new();
            while let Some((class, sig)) = queue.pop() {
                if !seen.insert((class.clone(), sig.clone())) {
                    continue;
                }
                let declared = self.declared.get(&class).is_some_and(|d| d.contains(&sig));
                if declared {
                    if calls.entry(class.clone()).or_default().insert(sig.clone()) {
                        self.external.insert(class.clone());
                    }
                    if let Some(subtypes) = children.get(&class) {
                        for child in subtypes {
                            queue.push((child.clone(), sig.clone()));
                        }
                    }
                } else if let Some(parents) = self.parents.get(&class) {
                    for parent in parents {
                        if !self.interfaces.contains(&class) && self.interfaces.contains(parent) {
                            continue;
                        }
                        queue.push((parent.clone(), sig.clone()));
                    }
                }
            }
        }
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
    test: bool,
    test_method_end: usize,
    single: bool,
    classes: Vec<(usize, &'a str)>,
    scopes: Vec<(usize, usize)>,
    bindings: Vec<(&'a str, &'a str)>,
}

impl<'a> References<'a> {
    // In a single top-level class with no nested types, a reference to
    // another receiver cannot affect any declaration in the file.
    pub fn local(root: Node) -> Self {
        let mut c = root.walk();
        let mut declarations = root.named_children(&mut c).filter(|n| !is_comment(*n));
        let single = declarations.next().is_some_and(|n| {
            n.k() == "class_declaration"
                && n.child_by_field_name("body").is_some_and(|b| {
                    let mut c = b.walk();
                    !b.named_children(&mut c).any(|m| {
                        matches!(
                            m.k(),
                            "class_declaration" | "interface_declaration" | "enum_declaration"
                        )
                    })
                })
        }) && declarations.next().is_none();
        Self {
            single,
            ..Self::default()
        }
    }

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
                | "interface_declaration"
                | "method_declaration"
                | "constructor_declaration"
                | "block"
                | "for_statement"
                | "enhanced_for_statement"
                | "formal_parameter"
                | "local_variable_declaration"
                | "type_identifier"
                | "field_access"
                | "method_invocation"
        ) {
            return;
        }
        let start = n.start_byte();
        if !self.test && kind == "method_declaration" && is_test_method(n, ctx) {
            self.test_method_end = n.end_byte();
        }
        while self.scopes.last().is_some_and(|&(end, _)| end <= start) {
            let (_, size) = self.scopes.pop().unwrap();
            self.bindings.truncate(size);
        }
        while self.classes.last().is_some_and(|&(end, _)| end <= start) {
            self.classes.pop();
        }
        match kind {
            "class_declaration" | "interface_declaration" => {
                self.enter_type(n, ctx, index);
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
            "type_identifier" => {
                if !self.single
                    && !self.test
                    && start >= self.test_method_end
                    && !self
                        .classes
                        .last()
                        .is_some_and(|(_, name)| eq_ci(name, ctx.text(n)))
                {
                    index.types.insert(simple(ctx.text(n)));
                }
            }
            "formal_parameter" | "local_variable_declaration" => self.bind(n, ctx),
            _ => {
                self.reference(n, ctx, index);
            }
        }
    }

    fn enter_type(&mut self, n: Node, ctx: &Ctx<'a, '_>, index: &mut Project) {
        if self.classes.is_empty() {
            self.test = is_test_class(n, ctx);
        }
        index.record_type(n, ctx);
        self.scopes.push((n.end_byte(), self.bindings.len()));
        if let Some(name) = name_of(n, ctx) {
            self.classes.push((n.end_byte(), name));
        }
        if let Some(body) = n.child_by_field_name("body") {
            let mut c = body.walk();
            let Some(class) = name_of(n, ctx).map(simple) else {
                return;
            };
            if self.test {
                index.test_types.insert(class.clone());
            }
            let methods = index.declared.entry(class.clone()).or_default();
            let mut overloaded = false;
            for f in body.named_children(&mut c) {
                match f.k() {
                    "field_declaration" => {
                        let start = self.bindings.len();
                        self.bind(f, ctx);
                        for (name, ty) in &self.bindings[start..] {
                            index
                                .returns
                                .entry(simple(name))
                                .or_default()
                                .insert(simple(ty));
                        }
                    }
                    "method_declaration" => {
                        if let Some(id) = name_of(f, ctx) {
                            overloaded |= !methods.insert((simple(id), arity(f)));
                            if let Some(ty) = f
                                .child_by_field_name("type")
                                .filter(|t| t.k() != "void_type")
                            {
                                index
                                    .returns
                                    .entry(simple(id))
                                    .or_default()
                                    .insert(simple(ctx.text(ty)));
                            }
                        }
                    }
                    _ => {}
                }
            }
            if overloaded {
                let mut c = body.walk();
                for m in body
                    .named_children(&mut c)
                    .filter(|m| m.k() == "method_declaration")
                {
                    if let Some(id) = name_of(m, ctx) {
                        let sig = (simple(id), arity(m));
                        index
                            .overloads
                            .entry((class.clone(), sig))
                            .or_default()
                            .insert(parameters(m, ctx));
                    }
                }
            }
        }
    }

    fn reference(&self, n: Node, ctx: &Ctx<'a, '_>, index: &mut Project) {
        let kind = n.k();
        let test = self.test || n.start_byte() < self.test_method_end;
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
            Some(o)
                if o.k() == "field_access"
                    && o.child_by_field_name("object")
                        .is_some_and(|t| eq_ci(ctx.text(t), "this")) =>
            {
                o.child_by_field_name("field").and_then(|f| {
                    self.bindings
                        .iter()
                        .find(|(id, _)| eq_ci(id, ctx.text(f)))
                        .map(|(_, ty)| *ty)
                })
            }
            Some(o) if o.k() == "object_creation_expression" => {
                o.child_by_field_name("type").map(|t| ctx.text(t))
            }
            _ => None,
        };
        if self.single && target.is_some_and(|ty| !owner.is_some_and(|c| eq_ci(ty, c))) {
            return;
        }
        if kind == "field_access" {
            if test {
                return;
            }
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
                if !test
                    && count > 0
                    && (!self.single
                        || !index.overloads.is_empty()
                        || !owner.is_some_and(|o| eq_ci(o, &class)))
                {
                    let types = self.argument_types(n, ctx);
                    index
                        .arguments
                        .entry((class.clone(), sig.clone()))
                        .or_default()
                        .insert(types);
                }
                let calls = if test {
                    &mut index.tests
                } else {
                    &mut index.calls
                };
                calls.entry(class).or_default().insert(sig);
            } else if let Some(obj) = n.child_by_field_name("object") {
                if let Some(member) = obj
                    .child_by_field_name("name")
                    .or_else(|| obj.child_by_field_name("field"))
                {
                    index.chains.push((test, simple(ctx.text(member)), sig));
                }
            }
        }
    }

    fn argument_types(&self, n: Node, ctx: &Ctx) -> ArgTypes {
        args(n)
            .into_iter()
            .map(|a| match a.k() {
                "identifier" => self
                    .bindings
                    .iter()
                    .rev()
                    .find(|(id, _)| eq_ci(id, ctx.text(a)))
                    .map(|(_, ty)| normalized(ty))
                    .unwrap_or_default(),
                "object_creation_expression" | "cast_expression" => a
                    .child_by_field_name("type")
                    .map(|t| normalized(ctx.text(t)))
                    .unwrap_or_default(),
                "string_literal" => "string".into(),
                "int" => "integer".into(),
                "boolean" | "true" | "false" => "boolean".into(),
                _ => String::new(),
            })
            .collect()
    }
}
