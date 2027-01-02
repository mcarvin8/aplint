use crate::rules::prelude::*;
use std::collections::{HashMap, HashSet};

type Calls = HashMap<String, HashSet<Signature>>;
type Signature = (String, usize);
type Overloads<T = Vec<String>> = HashMap<(String, Signature), HashSet<T>>;

#[derive(Clone, Default, Eq, PartialEq, Hash)]
struct ArgTypes {
    types: Vec<String>,
    // Fields and method results may be declared in other files. A missing
    // arity denotes a field, including an enum constant.
    pending: Vec<(usize, String, String, Option<usize>)>,
}

#[derive(Clone, Eq, PartialEq, Hash)]
struct Member {
    owner: String,
    arity: Option<usize>,
    ty: String,
}

// Calls with equal arity can have different return types. Narrow only
// when every matching declaration agrees, regardless of indexing order.
fn unique_return<'a>(
    members: &'a HashSet<Member>,
    owner: Option<&str>,
    count: Option<usize>,
) -> Option<&'a str> {
    let mut types = members
        .iter()
        .filter(|m| m.arity == count && owner.is_none_or(|o| o == m.owner))
        .map(|m| m.ty.as_str());
    let first = types.next()?;
    types.all(|ty| ty == first).then_some(first)
}

#[derive(Clone, PartialEq)]
struct Chain {
    test: bool,
    receiver: Option<String>,
    factories: Vec<Signature>,
    implicit_field: bool,
    member: String,
    arity: Option<usize>,
    sig: Signature,
    args: ArgTypes,
}

#[derive(Clone, Default, PartialEq)]
pub(crate) struct Project {
    pub graph: Option<Box<crate::rules::graph::Graph>>,
    pub standalone: bool,
    pub calls: Calls,
    pub tests: Calls,
    declared: Calls,
    overrides: Calls,
    super_calls: Vec<(bool, String, Signature, ArgTypes)>,
    overloads: Overloads,
    selected: Overloads,
    arguments: Overloads<ArgTypes>,
    test_arguments: Overloads<ArgTypes>,

    pub test_types: HashSet<String>,
    returns: HashMap<String, HashSet<Member>>,
    enum_types: HashSet<String>,
    chains: Vec<Chain>,
    // Apex LS withholds Unused issues for types with unresolved schema references.
    schema_references: HashSet<(String, String)>,
    unresolved: HashSet<String>,
    dependencies: HashSet<String>,
    pub controllers: HashSet<String>,
    pub types: HashSet<String>,
    incomplete: HashSet<String>,
    pub fields: HashSet<(String, String)>,
    parents: HashMap<String, Vec<String>>,
    interfaces: HashSet<String>,
    pub risky: HashSet<String>,
}

// Only nested test helpers have qualified keys. Production classes
// continue to share the simple names used by the hierarchy index.
fn indexed_name<'a>(declared: &Calls, name: &'a str) -> &'a str {
    match name.rsplit_once('.') {
        Some((_, short)) if !declared.contains_key(name) => short,
        _ => name,
    }
}

fn record_type_name(arg: &str) -> bool {
    matches!(
        arg,
        "sobject"
            | "account"
            | "contact"
            | "lead"
            | "opportunity"
            | "case"
            | "user"
            | "task"
            | "event"
            | "campaign"
    ) || ["__c", "__e", "__mdt", "__b", "__x"]
        .iter()
        .any(|suffix| arg.ends_with(suffix))
}

fn normalized(ty: &str) -> String {
    let ty = ty
        .to_ascii_lowercase()
        .replace(char::is_whitespace, "")
        .replace("schema.", "")
        .replace("system.", "");
    if let Some(element) = ty.strip_suffix("[]") {
        format!("list<{element}>")
    } else {
        ty
    }
}

fn parameters(n: Node, ctx: &Ctx) -> Vec<String> {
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

// PMD associates unused properties with accessors beginning on the
// same source line. A getter and setter can each produce a finding.
pub fn inline_accessors(field: Node) -> Option<(Node, Node)> {
    let list = field.named_child(field.named_child_count().checked_sub(1)? as u32)?;
    if list.k() != "accessor_list" {
        return None;
    }
    let id = field
        .child_by_field_name("declarator")?
        .child_by_field_name("name")?;
    if list.named_child(0)?.start_position().row != id.start_position().row {
        return None;
    }
    Some((id, list))
}

pub fn arity(n: Node) -> usize {
    n.child_by_field_name("parameters").map_or(0, |p| {
        let mut c = p.walk();
        p.named_children(&mut c)
            .filter(|x| x.kind() == "formal_parameter")
            .count()
    })
}

// Walk only the superclass chain. Invalid projects may contain cycles.
fn bases<'a>(
    class: &'a str,
    parents: &'a HashMap<String, Vec<String>>,
    interfaces: &'a HashSet<String>,
) -> impl Iterator<Item = &'a str> {
    let mut seen = HashSet::new();
    std::iter::successors(Some(class), move |name| {
        parents
            .get(*name)?
            .iter()
            .find(|p| !interfaces.contains(*p))
            .map(String::as_str)
    })
    .take_while(move |name| seen.insert(*name))
    .skip(1)
}

impl Project {
    pub fn resolve_schema(&mut self, objects: &HashSet<String>, dependencies: &HashSet<String>) {
        self.unresolved.clear();
        self.dependencies.clone_from(dependencies);
        for (owner, ty) in &self.schema_references {
            if !objects.contains(ty)
                && !ty
                    .split_once("__")
                    .is_some_and(|(ns, _)| dependencies.contains(ns))
            {
                self.unresolved.insert(owner.clone());
            }
        }
    }

    // Apex LS treats methods with parameters from namespace-only package
    // dependencies as used, since their signatures cannot be resolved.
    pub fn external_parameter(&self, m: Node, ctx: &Ctx) -> bool {
        if self.dependencies.is_empty() {
            return false;
        }
        parameters(m, ctx).iter().any(|ty| {
            ty.split(['<', '>', ',', '[', ']']).any(|part| {
                part.split_once("__")
                    .or_else(|| part.split_once('.'))
                    .is_some_and(|(prefix, _)| self.dependencies.contains(prefix))
            })
        })
    }

    pub fn can_check(&self, class: &str, n: Node, ctx: &Ctx) -> bool {
        self.declared.contains_key(class)
            && (self.unresolved.is_empty()
                || !top_level_class(n)
                    .and_then(|t| name_of(t, ctx))
                    .is_some_and(|name| self.unresolved.contains(&simple(name))))
    }

    pub fn check_properties(&self, class: &str) -> bool {
        // Data-only types may be populated by deserialization.
        self.declared
            .get(class)
            .is_some_and(|methods| !methods.is_empty())
    }

    pub fn incomplete(&self, class: &str) -> bool {
        self.incomplete.contains(class)
    }

    // Prefer exact parameter types, then assignable base types. Keep all
    // tied candidates when Apex expressions don't give enough information.
    fn match_score(&self, owner: &str, param: &str, arg: &str) -> usize {
        if arg.is_empty() {
            return 0;
        }
        if param == arg {
            return 2;
        }
        // An inner type can be unqualified within its declaring class.
        if arg.contains('.') || param.contains('.') {
            fn parts<'a>(ty: &'a str, owner: &'a str) -> impl Iterator<Item = &'a str> {
                ty.split_inclusive(['<', ',']).map(move |part| {
                    part.strip_prefix(owner)
                        .and_then(|tail| tail.strip_prefix('.'))
                        .unwrap_or(part)
                })
            }
            if parts(param, owner).eq(parts(arg, owner)) {
                return 2;
            }
        }
        // Prefer an SObject overload for known record types. Keep ties for
        // unknown types and allow local classes to shadow standard objects.
        if param == "sobject" && !self.declared.contains_key(arg) && record_type_name(arg) {
            return 1;
        }
        if param == "exception"
            && matches!(
                arg,
                "aurahandledexception"
                    | "dmlexception"
                    | "queryexception"
                    | "calloutexception"
                    | "nullpointerexception"
                    | "typeexception"
                    | "stringexception"
                    | "listexception"
                    | "mathexception"
            )
            && !self.declared.contains_key(arg)
        {
            return 1;
        }
        if param == "list<sobject>"
            && arg
                .strip_prefix("list<")
                .and_then(|ty| ty.strip_suffix('>'))
                .is_some_and(|ty| record_type_name(ty) && !self.declared.contains_key(ty))
        {
            return 1;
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
        // Test calls count only for helpers declared in test classes.
        for (key, args) in std::mem::take(&mut self.test_arguments) {
            if self.test_types.contains(&key.0) {
                self.arguments.entry(key).or_default().extend(args);
            }
        }
        for (key, args) in std::mem::take(&mut self.arguments) {
            let Some(options) = self.overloads.get(&key).filter(|s| s.len() > 1) else {
                continue;
            };
            let mut selected = HashSet::new();
            for mut call in args {
                for (i, owner, name, count) in call.pending {
                    if count.is_none() && self.enum_types.contains(&owner) {
                        call.types[i] = owner;
                        continue;
                    }
                    let Some(members) = self.returns.get(&name) else {
                        continue;
                    };
                    let owner = indexed_name(&self.declared, &owner);
                    if let Some(ty) = unique_return(members, Some(owner), count) {
                        call.types[i] = ty.to_owned();
                    }
                }
                let scores: Vec<_> = options
                    .iter()
                    .map(|params| {
                        let score: usize = params
                            .iter()
                            .zip(&call.types)
                            .map(|(p, a)| self.match_score(&key.0, p, a))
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
            self.selected.insert(key, selected);
        }
    }

    pub fn matches_overload(&self, class: &str, sig: &Signature, m: Node, ctx: &Ctx) -> bool {
        self.selected.is_empty()
            || self
                .selected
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
            self.record_type(n, ctx, &str::to_ascii_lowercase);
        }
    }

    fn record_type(&mut self, n: Node, ctx: &Ctx, qualify: &impl Fn(&str) -> String) {
        let Some(name) = name_of(n, ctx).map(qualify) else {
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
                                .map(|t| qualify(&parent_type(ctx.text(t)))),
                        );
                    } else {
                        parents.push(qualify(&parent_type(ctx.text(list))));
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
        if let Some(graph) = other.graph {
            self.graph
                .get_or_insert_with(Default::default)
                .merge(*graph);
        }
        for (class, calls) in other.calls {
            self.calls.entry(class).or_default().extend(calls);
        }
        for (class, parents) in other.parents {
            self.parents.entry(class).or_default().extend(parents);
        }
        for (class, calls) in other.tests {
            self.tests.entry(class).or_default().extend(calls);
        }
        for (class, methods) in other.overrides {
            self.overrides.entry(class).or_default().extend(methods);
        }
        for (class, methods) in other.declared {
            self.declared.entry(class).or_default().extend(methods);
        }
        for (k, v) in other.arguments {
            self.arguments.entry(k).or_default().extend(v);
        }
        for (k, v) in other.test_arguments {
            self.test_arguments.entry(k).or_default().extend(v);
        }
        for (k, v) in other.overloads {
            self.overloads.entry(k).or_default().extend(v);
        }
        self.enum_types.extend(other.enum_types);
        self.test_types.extend(other.test_types);
        self.chains.extend(other.chains);
        self.super_calls.extend(other.super_calls);
        for (name, types) in other.returns {
            self.returns.entry(name).or_default().extend(types);
        }
        self.schema_references.extend(other.schema_references);
        self.types.extend(other.types);

        self.fields.extend(other.fields);
        self.interfaces.extend(other.interfaces);
        self.risky.extend(other.risky);
        self
    }

    // Dispatch from an implementation to its base declaration, then from
    // the base to overriding methods. Never propagate unrelated overloads
    // across sibling classes just because they have the same parent.
    pub fn resolve(&mut self) {
        let aliases: Vec<_> = self
            .tests
            .keys()
            .filter(|name| name.contains('.') && !self.declared.contains_key(*name))
            .cloned()
            .collect();
        for name in aliases {
            let short = simple(&name);
            if let Some(calls) = self.tests.remove(&name) {
                self.tests.entry(short).or_default().extend(calls);
            }
        }
        self.resolve_chains();
        self.inherited_overloads();
        self.resolve_inheritance();
        self.resolve_bases();
        self.resolve_overloads();
    }

    // A child can add overloads of an inherited method. An exact base
    // signature wins over less specific local candidates of the same arity.
    fn inherited_overloads(&mut self) {
        if self.parents.is_empty() || self.overloads.is_empty() {
            return;
        }
        for (test, arguments, calls) in [
            (false, &mut self.arguments, &mut self.calls),
            (true, &mut self.test_arguments, &mut self.tests),
        ] {
            arguments.retain(|key, invocations| {
                let (class, sig) = key;
                if !self.parents.contains_key(class) {
                    return true;
                }
                let Some(local) = self.overloads.get(key) else {
                    return true;
                };
                invocations.retain(|call| {
                    if local.contains(&call.types) || call.types.iter().any(String::is_empty) {
                        return true;
                    }
                    for parent in bases(class, &self.parents, &self.interfaces) {
                        if !self.declared.get(parent).is_some_and(|d| d.contains(sig)) {
                            continue;
                        }
                        if self
                            .overloads
                            .get(&(parent.to_owned(), sig.clone()))
                            .is_some_and(|params| params.contains(&call.types))
                        {
                            self.super_calls
                                .push((test, class.clone(), sig.clone(), call.clone()));
                            return false;
                        }
                        break;
                    }
                    true
                });
                if invocations.is_empty() {
                    if let Some(sigs) = calls.get_mut(class) {
                        sigs.remove(sig);
                    }
                    return false;
                }
                true
            });
        }
    }

    // A super call is statically bound. A concrete override also uses its
    // base contract. Neither should trigger dispatch into sibling classes.
    fn resolve_bases(&mut self) {
        let mut pending = std::mem::take(&mut self.super_calls);
        for (class, overrides) in &self.overrides {
            for (test, calls) in [(false, &self.calls), (true, &self.tests)] {
                if let Some(called) = calls.get(class) {
                    for sig in overrides.intersection(called) {
                        pending.push((test, class.clone(), sig.clone(), ArgTypes::default()));
                    }
                }
            }
        }
        for (test, class, sig, args) in pending {
            for parent in bases(&class, &self.parents, &self.interfaces) {
                if !self.declared.get(parent).is_some_and(|d| d.contains(&sig)) {
                    continue;
                }
                let calls = if test {
                    &mut self.tests
                } else {
                    &mut self.calls
                };
                calls
                    .entry(parent.to_owned())
                    .or_default()
                    .insert(sig.clone());
                if !args.types.is_empty() {
                    let arguments = if test {
                        &mut self.test_arguments
                    } else {
                        &mut self.arguments
                    };
                    arguments
                        .entry((parent.to_owned(), sig.clone()))
                        .or_default()
                        .insert(args.clone());
                }
                if !self.overrides.get(parent).is_some_and(|d| d.contains(&sig)) {
                    break;
                }
            }
        }
    }

    // Restrict chained calls to types returned by the preceding member.
    fn resolve_chains(&mut self) {
        for Chain {
            test,
            receiver,
            factories,
            implicit_field,
            member,
            arity,
            sig,
            args,
        } in self.chains.drain(..)
        {
            let Some(types) = self.returns.get(&member) else {
                continue;
            };
            let calls = if test {
                &mut self.tests
            } else {
                &mut self.calls
            };
            // Work outwards from the first known receiver. Keep a result
            // only when the matching overloads agree on its type.
            let mut receiver = receiver
                .as_deref()
                .map(|ty| indexed_name(&self.declared, ty));
            for (name, count) in factories.iter().rev() {
                receiver = self
                    .returns
                    .get(name)
                    .and_then(|members| unique_return(members, receiver, Some(*count)))
                    .map(|ty| indexed_name(&self.declared, ty));
            }
            let candidates = types.iter().filter(|m| m.arity == arity);
            // An inherited or unresolved member may not have a declaration
            // on the receiver itself. Preserve all plausible targets then.
            let known = receiver.and_then(|r| {
                std::iter::once(r)
                    .chain(bases(r, &self.parents, &self.interfaces))
                    .find(|ty| candidates.clone().any(|m| m.owner == *ty))
            });
            if implicit_field && known.is_none() {
                continue;
            }
            for member in candidates {
                if known.is_some_and(|r| r != member.owner) {
                    continue;
                }
                let ty = indexed_name(&self.declared, &member.ty);
                if self
                    .declared
                    .get(ty)
                    .is_some_and(|methods| methods.contains(&sig))
                    || self.parents.contains_key(ty)
                {
                    if !args.types.is_empty()
                        && self.overloads.contains_key(&(ty.to_owned(), sig.clone()))
                    {
                        let arguments = if test {
                            &mut self.test_arguments
                        } else {
                            &mut self.arguments
                        };
                        arguments
                            .entry((ty.to_owned(), sig.clone()))
                            .or_default()
                            .insert(args.clone());
                    }
                    calls.entry(ty.to_owned()).or_default().insert(sig.clone());
                }
            }
        }
    }

    fn resolve_inheritance(&mut self) {
        if self.parents.is_empty() {
            return;
        }
        let mut children: HashMap<String, Vec<String>> = HashMap::new();
        let mut callbacks = Vec::new();
        for (child, parents) in &self.parents {
            for parent in parents {
                // Implementing a test-local interface references the type,
                // even when its methods have no callers.
                if self.interfaces.contains(parent) && self.test_types.contains(parent) {
                    self.types.insert(parent.clone());
                }
                if !self.declared.contains_key(parent) {
                    let methods: &[(&str, usize)] = match simple(parent).as_str() {
                        "stubprovider" => &[("handlemethodcall", 6)],
                        "comparable" => &[("compareto", 1)],
                        "httpcalloutmock" => &[("respond", 1)],
                        "webservicemock" => &[("doinvoke", 9)],
                        "queueable" | "schedulable" | "finalizer" => &[("execute", 1)],
                        "batchablecontext" => &[("getjobid", 0), ("getchildjobid", 0)],
                        "batchable" => &[("start", 1), ("execute", 2), ("finish", 1)],
                        "stateful" | "allowscallouts" | "raisesplatformevents" => &[],
                        "iterable" => &[("iterator", 0)],
                        "iterator" => &[("hasnext", 0), ("next", 0)],
                        _ => {
                            self.incomplete.insert(child.clone());
                            continue;
                        }
                    };
                    // Platform calls dispatch like normal calls. The first
                    // implementation may live in a superclass.
                    if !methods.is_empty() {
                        callbacks.extend(
                            methods
                                .iter()
                                .map(|&(name, arity)| (child.clone(), (name.to_string(), arity))),
                        );
                        self.calls.entry(child.clone()).or_default().extend(
                            methods
                                .iter()
                                .map(|&(name, count)| (name.to_owned(), count)),
                        );
                    }
                    continue;
                }
                children
                    .entry(parent.clone())
                    .or_default()
                    .push(child.clone());
            }
        }
        // A field accessed on a subclass may be declared on a base class.
        let mut inherited_fields = Vec::new();
        for (class, field) in &self.fields {
            if !self.parents.contains_key(class) {
                continue;
            }
            let Some(declarations) = self.returns.get(field) else {
                continue;
            };
            if let Some(base) = bases(class, &self.parents, &self.interfaces).find(|ty| {
                declarations
                    .iter()
                    .any(|m| m.arity.is_none() && m.owner == *ty)
            }) {
                inherited_fields.push((base.to_owned(), field.clone()));
            }
        }
        self.fields.extend(inherited_fields);
        for calls in [&mut self.calls, &mut self.tests] {
            let mut queue: Vec<_> = calls
                .iter()
                .filter(|(c, _)| self.parents.contains_key(*c) || children.contains_key(*c))
                .flat_map(|(c, sigs)| sigs.iter().map(|sig| (c.clone(), sig.clone())))
                .collect();
            let mut seen = HashSet::new();
            // A platform interface may be implemented by an abstract base
            // with the actual callback supplied only by a concrete subtype.
            let mut dispatch = std::mem::take(&mut callbacks);
            // Resolve each receiver to the nearest declaration first.
            while let Some((class, sig)) = queue.pop() {
                if !seen.insert((class.clone(), sig.clone())) {
                    continue;
                }
                if self.declared.get(&class).is_some_and(|d| d.contains(&sig)) {
                    dispatch.push((class, sig));
                } else if let Some(parents) = self.parents.get(&class) {
                    for parent in parents {
                        if self.interfaces.contains(&class) || !self.interfaces.contains(parent) {
                            queue.push((parent.clone(), sig.clone()));
                        }
                    }
                }
            }
            // Dispatch through intermediate types even if they don't
            // redeclare the method. Never climb into a sibling interface.
            seen.clear();
            while let Some((class, sig)) = dispatch.pop() {
                if !seen.insert((class.clone(), sig.clone())) {
                    continue;
                }
                if self.declared.get(&class).is_some_and(|d| d.contains(&sig)) {
                    calls.entry(class.clone()).or_default().insert(sig.clone());
                }
                if let Some(subtypes) = children.get(&class) {
                    dispatch.extend(subtypes.iter().map(|child| (child.clone(), sig.clone())));
                }
            }
        }
    }

    // Follow implements and extends edges only after all packages are indexed.
    pub fn finish(&mut self) {
        if let Some(graph) = &mut self.graph {
            graph.finish(&self.parents);
        }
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

struct LocalField<'a> {
    owner: &'a str,
    class_end: usize,
    declaration: std::ops::Range<usize>,
    binding: usize,
}

// Preorder traversal lets us expire bindings by source range instead of walking
// ancestors and searching the method body again for each receiver.
#[derive(Default)]
pub(crate) struct References<'a> {
    test: bool,
    test_inner: Vec<&'a str>,
    test_method_end: usize,
    subclass: Option<(usize, String)>,
    method: Option<(usize, &'a str, usize)>,
    enums: Vec<(&'a str, &'a str)>,
    single: bool,
    classes: Vec<(usize, &'a str)>,
    scopes: Vec<(usize, usize)>,
    bindings: Vec<(&'a str, &'a str)>,
    local_fields: Vec<LocalField<'a>>,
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

    fn local_field_use(&mut self, n: Node, ctx: &Ctx<'a, '_>, index: &mut Project) {
        let pos = n.start_byte();
        let id = ctx.text(n);
        self.local_fields.retain(|field| {
            if pos >= field.class_end {
                return false;
            }
            if field.declaration.contains(&pos) || !eq_ci(self.bindings[field.binding].0, id) {
                return true;
            }
            // A local or parameter shadows the field. Qualified
            // accesses are resolved separately by reference().
            if self.bindings[field.binding + 1..]
                .iter()
                .any(|(name, _)| eq_ci(name, id))
                || n.parent().is_some_and(|parent| {
                    parent.k() == "field_access" && parent.child_by_field_name("field") == Some(n)
                })
            {
                return true;
            }
            index.fields.insert((simple(field.owner), simple(id)));
            false
        });
    }

    pub fn record(&mut self, n: Node, ctx: &Ctx<'a, '_>, index: &mut Project) {
        let kind = n.k();
        if kind == "identifier" && self.local_fields.is_empty() {
            return;
        }
        if !matches!(
            kind,
            "identifier"
                | "class_declaration"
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
        if kind == "method_declaration" {
            self.method = name_of(n, ctx).map(|id| (n.end_byte(), id, arity(n)));
            if !self.test && is_test_method(n, ctx) {
                self.test_method_end = n.end_byte();
            }
        }
        while self.scopes.last().is_some_and(|&(end, _)| end <= start) {
            let (_, size) = self.scopes.pop().unwrap();
            self.bindings.truncate(size);
        }
        while self.classes.last().is_some_and(|&(end, _)| end <= start) {
            self.classes.pop();
        }
        match kind {
            "identifier" => {
                if start >= self.test_method_end {
                    self.local_field_use(n, ctx, index);
                }
            }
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
                self.schema_reference(ctx.text(n), index);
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

    // Test helpers are frequently repeated across unrelated test classes.
    fn class_key(&self, name: &str) -> String {
        if self.test_inner.iter().any(|inner| eq_ci(inner, name)) {
            if let Some(&(_, outer)) = self.classes.first() {
                return format!("{}.{}", simple(outer), simple(name));
            }
        }
        name.to_ascii_lowercase()
    }

    fn return_type(&self, ty: &str) -> String {
        if self.test_inner.is_empty() {
            normalized(ty)
        } else {
            normalized(&self.class_key(ty))
        }
    }

    fn enter_type(&mut self, n: Node, ctx: &Ctx<'a, '_>, index: &mut Project) {
        if self.classes.is_empty() {
            index.standalone = self.single;
            self.test = is_test_class(n, ctx);
            self.test_inner.clear();
        }
        self.scopes.push((n.end_byte(), self.bindings.len()));
        if let Some(name) = name_of(n, ctx) {
            self.classes.push((n.end_byte(), name));
        }
        if self.test && self.classes.len() == 1 {
            if let Some(body) = n.child_by_field_name("body") {
                let mut c = body.walk();
                self.test_inner.extend(
                    body.named_children(&mut c)
                        .filter(|m| m.k() == "class_declaration")
                        .filter_map(|m| name_of(m, ctx)),
                );
            }
        }
        index.record_type(n, ctx, &|id| self.class_key(id));
        if let Some(body) = n.child_by_field_name("body") {
            let mut c = body.walk();
            let Some(class) = name_of(n, ctx).map(|id| self.class_key(id)) else {
                return;
            };
            if n.child_by_field_name("superclass").is_some() {
                self.subclass = Some((n.end_byte(), class.clone()));
            }
            if self.test {
                index.test_types.insert(class.clone());
            }
            let methods = index.declared.entry(class.clone()).or_default();
            let mut overloaded = false;
            for f in body.named_children(&mut c) {
                match f.k() {
                    "enum_declaration" => {
                        if let (Some(&(_, owner)), Some(id)) =
                            (self.classes.last(), name_of(f, ctx))
                        {
                            self.enums.push((owner, id));
                            index.enum_types.insert(format!("{}.{}", class, simple(id)));
                        }
                    }
                    "field_declaration" => {
                        let start = self.bindings.len();
                        self.bind(f, ctx);
                        if !self.test {
                            if let Some(&(class_end, owner)) = self.classes.last() {
                                for binding in start..self.bindings.len() {
                                    self.local_fields.push(LocalField {
                                        class_end,
                                        owner,
                                        declaration: f.byte_range(),
                                        binding,
                                    });
                                }
                            }
                        }
                        for (name, ty) in &self.bindings[start..] {
                            index
                                .returns
                                .entry(simple(name))
                                .or_default()
                                .insert(Member {
                                    owner: class.clone(),
                                    arity: None,
                                    ty: self.return_type(ty),
                                });
                        }
                    }
                    "method_declaration" => {
                        if let Some(id) = name_of(f, ctx) {
                            let sig = (simple(id), arity(f));
                            if index.parents.contains_key(&class)
                                && has_modifier(f, "override", ctx)
                            {
                                index
                                    .overrides
                                    .entry(class.clone())
                                    .or_default()
                                    .insert(sig.clone());
                            }
                            let count = sig.1;
                            overloaded |= !methods.insert(sig);
                            if let Some(ty) = f
                                .child_by_field_name("type")
                                .filter(|t| t.k() != "void_type")
                            {
                                index.returns.entry(simple(id)).or_default().insert(Member {
                                    owner: class.clone(),
                                    arity: Some(count),
                                    ty: self.return_type(ctx.text(ty)),
                                });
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

    fn schema_reference(&self, ty: &str, index: &mut Project) {
        // Only explicit namespace__Object__c types, never ordinary custom
        // fields or namespace-like text in SOQL, comments or strings.
        let Some((prefix, rest)) = ty.split_once("__") else {
            return;
        };
        let Some((name, suffix)) = rest.split_once("__") else {
            return;
        };
        if !prefix.is_empty() && !name.is_empty() && (eq_ci(suffix, "c") || eq_ci(suffix, "mdt")) {
            if let Some((_, owner)) = self.classes.first() {
                index.schema_references.insert((simple(owner), simple(ty)));
            }
        }
    }

    fn reference(&self, n: Node, ctx: &Ctx<'a, '_>, index: &mut Project) {
        let kind = n.k();
        let test = self.test || n.start_byte() < self.test_method_end;
        let owner = self.classes.last().map(|&(_, name)| name);
        let object = n.child_by_field_name("object");
        let target = match object {
            None => owner,
            Some(o) => self.receiver(o, ctx, owner, 0),
        };
        // Explicit platform qualifiers take precedence over local names.
        if target.is_some_and(|ty| {
            ty.split_once('.')
                .is_some_and(|(ns, _)| eq_ci(ns, "Schema") || eq_ci(ns, "System"))
        }) {
            return;
        }
        if self.single && target.is_some_and(|ty| !owner.is_some_and(|c| eq_ci(ty, c))) {
            return;
        }
        if let Some(ty) = object.filter(|o| o.k() == "identifier" && ctx.text(*o).contains("__")) {
            self.schema_reference(ctx.text(ty), index);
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
            if object.is_some_and(|o| o.k() == "super") {
                if let Some(class) = owner {
                    index.super_calls.push((
                        test,
                        self.class_key(class),
                        sig,
                        self.argument_types(n, ctx),
                    ));
                }
                return;
            }
            // A bare call in a nested class can refer to an enclosing static method.
            let target = if object.is_none() && self.classes.len() > 1 {
                self.classes
                    .iter()
                    .rev()
                    .map(|&(_, id)| id)
                    .find(|id| {
                        index
                            .declared
                            .get(&self.class_key(id))
                            .is_some_and(|decls| decls.contains(&sig))
                    })
                    .or(target)
            } else {
                target
            };
            if let Some(class) = target {
                let same_owner = owner.is_some_and(|o| eq_ci(o, class));
                let class = if self.test {
                    self.class_key(class)
                } else {
                    simple(class)
                };
                // An unbound identifier may name a static type or a field
                // declared by a superclass in a different file.
                if let Some((_, receiver)) = self.subclass.as_ref().filter(|(end, receiver)| {
                    !same_owner
                        && n.start_byte() < *end
                        && owner.is_some_and(|o| eq_ci(o, receiver))
                        && object
                            .is_some_and(|o| o.k() == "identifier" && eq_ci(ctx.text(o), &class))
                        && !self.bindings.iter().any(|(id, _)| eq_ci(id, &class))
                }) {
                    index.chains.push(Chain {
                        test,
                        receiver: Some(receiver.clone()),
                        factories: Vec::new(),
                        implicit_field: true,
                        member: class.clone(),
                        arity: None,
                        sig: sig.clone(),
                        args: self.argument_types(n, ctx),
                    });
                }
                if same_owner
                    && self.method.is_some_and(|(end, id, size)| {
                        n.start_byte() < end && eq_ci(id, method) && size == count
                    })
                    && (count == 0
                        || index
                            .overloads
                            .get(&(class.clone(), sig.clone()))
                            .is_none_or(|s| s.len() <= 1))
                {
                    // A recursive call alone cannot make a method reachable.
                    return;
                }
                if count > 0 && (!self.single || !index.overloads.is_empty() || !same_owner) {
                    let types = self.argument_types(n, ctx);
                    let arguments = if test {
                        &mut index.test_arguments
                    } else {
                        &mut index.arguments
                    };
                    arguments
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
                    if obj.child_by_field_name("object").is_some_and(|receiver| {
                        let qualifier = ctx.text(receiver).split('.').next().unwrap_or_default();
                        eq_ci(qualifier, "System") || eq_ci(qualifier, "Schema")
                    }) {
                        return;
                    }
                    let mut factories = Vec::new();
                    let mut base = obj.child_by_field_name("object");
                    let receiver = loop {
                        let Some(node) = base else { break owner };
                        if let Some(ty) = self.receiver(node, ctx, owner, 0) {
                            break Some(ty);
                        }
                        if node.k() != "method_invocation" || factories.len() >= 16 {
                            break None;
                        }
                        let Some(id) = name_of(node, ctx) else {
                            break None;
                        };
                        factories.push((simple(id), args(node).len()));
                        base = node.child_by_field_name("object");
                    };
                    index.chains.push(Chain {
                        implicit_field: false,
                        test,
                        receiver: receiver.map(|name| self.class_key(name)),
                        factories,
                        member: simple(ctx.text(member)),
                        arity: (obj.k() == "method_invocation").then(|| args(obj).len()),
                        sig,
                        args: self.argument_types(n, ctx),
                    });
                }
            }
        }
    }

    fn receiver(
        &self,
        o: Node,
        ctx: &Ctx<'a, '_>,
        owner: Option<&'a str>,
        depth: usize,
    ) -> Option<&'a str> {
        if depth > 16 {
            return None;
        }
        let child = |n| self.receiver(n, ctx, owner, depth + 1);
        match o.k() {
            "this" => owner,
            "identifier" => {
                let id = ctx.text(o);
                Some(
                    self.bindings
                        .iter()
                        .rev()
                        .find(|(name, _)| eq_ci(name, id))
                        .map_or(id, |&(_, ty)| ty),
                )
            }
            "field_access" => {
                let qualifier = ctx.text(o.child_by_field_name("object")?);
                if !(eq_ci(qualifier, "this") || owner.is_some_and(|id| eq_ci(qualifier, id))) {
                    return None;
                }
                let field = ctx.text(o.child_by_field_name("field")?);
                self.bindings
                    .iter()
                    .find(|(id, _)| eq_ci(id, field))
                    .map(|(_, ty)| *ty)
            }
            "parenthesized_expression" => child(o.named_child(0)?),
            "cast_expression" | "object_creation_expression" => {
                o.child_by_field_name("type").map(|t| ctx.text(t))
            }
            "array_access" => element_type(child(o.child_by_field_name("array")?)?),
            "method_invocation" if name_of(o, ctx).is_some_and(|m| eq_ci(m, "get")) => {
                element_type(child(o.child_by_field_name("object")?)?)
            }
            _ => None,
        }
    }

    fn enum_constant(&self, n: Node, ctx: &Ctx<'a, '_>) -> Option<&'a str> {
        if n.k() != "field_access" {
            return None;
        }
        let qualifier = ctx.text(n.child_by_field_name("object")?);
        self.enums.iter().find_map(|&(owner, id)| {
            (eq_ci(id, qualifier) && self.classes.iter().any(|&(_, c)| c == owner)).then_some(id)
        })
    }

    fn argument_types(&self, n: Node, ctx: &Ctx<'a, '_>) -> ArgTypes {
        let mut pending = Vec::new();
        let types = args(n)
            .into_iter()
            .enumerate()
            .map(|(i, a)| match a.k() {
                "identifier" => self
                    .bindings
                    .iter()
                    .rev()
                    .find(|(id, _)| eq_ci(id, ctx.text(a)))
                    .map(|(_, ty)| normalized(ty))
                    .unwrap_or_default(),
                "array_creation_expression"
                | "map_creation_expression"
                | "object_creation_expression"
                | "cast_expression" => a
                    .child_by_field_name("type")
                    .map(|t| {
                        let ty = normalized(ctx.text(t));
                        if a.child_by_field_name("dimensions").is_some() {
                            format!("list<{ty}>")
                        } else {
                            ty
                        }
                    })
                    .unwrap_or_default(),
                "binary_expression" if string_concat(a, 0) => "string".into(),
                "ternary_expression" => {
                    let left = a
                        .child_by_field_name("consequence")
                        .and_then(|n| self.enum_constant(n, ctx));
                    let right = a
                        .child_by_field_name("alternative")
                        .and_then(|n| self.enum_constant(n, ctx));
                    if left == right {
                        left.map(normalized).unwrap_or_default()
                    } else {
                        String::new()
                    }
                }
                "field_access" => {
                    let owner = self.classes.last().map(|&(_, name)| name);
                    if let Some(ty) = self.enum_constant(a, ctx) {
                        return normalized(ty);
                    }
                    let field = a
                        .child_by_field_name("field")
                        .map(|f| ctx.text(f))
                        .unwrap_or_default();
                    if eq_ci(field, "SObjectType") {
                        return "sobjecttype".into();
                    }
                    // A record's Id is a value, whereas Account.Id is a schema token.
                    if let Some(obj) = a
                        .child_by_field_name("object")
                        .filter(|_| eq_ci(field, "Id"))
                    {
                        let ty = if obj.k() == "identifier" {
                            self.bindings
                                .iter()
                                .rev()
                                .find(|(name, _)| eq_ci(name, ctx.text(obj)))
                                .map(|(_, ty)| *ty)
                        } else {
                            self.receiver(obj, ctx, owner, 0)
                        };
                        if ty.is_some_and(|ty| record_type_name(&normalized(ty))) {
                            return "id".into();
                        }
                    }
                    if let Some(ty) = self.receiver(a, ctx, owner, 0) {
                        return normalized(ty);
                    }
                    if let Some(obj) = a.child_by_field_name("object") {
                        if let Some(ty) = self.receiver(obj, ctx, owner, 0) {
                            if obj.k() == "identifier" && record_type_name(&normalized(ty)) {
                                if !self.bindings.iter().any(|(id, _)| eq_ci(id, ctx.text(obj))) {
                                    return "sobjectfield".into();
                                }
                                if eq_ci(ty, "Account") && eq_ci(field, "Contacts") {
                                    return "list<contact>".into();
                                }
                            }
                            pending.push((i, self.class_key(ty), simple(field), None));
                        } else if obj.k() == "field_access" {
                            pending.push((i, normalized(ctx.text(obj)), simple(field), None));
                        }
                    }
                    String::new()
                }
                "method_invocation"
                    if name_of(a, ctx).is_some_and(|m| eq_ci(m, "getSObjectType"))
                        && args(a).is_empty() =>
                {
                    "sobjecttype".into()
                }
                "method_invocation" => {
                    let owner = self.classes.last().map(|&(_, name)| name);
                    if let Some(ty) = self.receiver(a, ctx, owner, 0) {
                        return normalized(ty);
                    }
                    let receiver = match a.child_by_field_name("object") {
                        None => owner,
                        Some(obj) => self.receiver(obj, ctx, owner, 0),
                    };
                    if let (Some(class), Some(id)) = (receiver, name_of(a, ctx)) {
                        let count = args(a).len();
                        if count == 0 && eq_ci(id, "keySet") {
                            if let Some((key, _)) = map_types(class) {
                                return format!("set<{}>", normalized(key));
                            }
                        }
                        if count == 0
                            && eq_ci(class, "ApexPages.StandardSetController")
                            && eq_ci(id, "getSelected")
                        {
                            return "list<sobject>".into();
                        }
                        pending.push((i, self.class_key(class), simple(id), Some(count)));
                    }
                    String::new()
                }
                "array_access" | "this" => self
                    .receiver(a, ctx, self.classes.last().map(|&(_, name)| name), 0)
                    .map(normalized)
                    .unwrap_or_default(),
                "string_literal" => "string".into(),
                "int" => "integer".into(),
                "boolean" | "true" | "false" => "boolean".into(),
                _ => String::new(),
            })
            .collect();
        ArgTypes { types, pending }
    }
}

// A literal on either side of a chain of additions forces string concatenation.
fn string_concat(n: Node, depth: usize) -> bool {
    if n.k() == "string_literal" {
        return true;
    }
    if n.k() != "binary_expression" || depth >= 16 || n.child(1).is_none_or(|op| op.kind() != "+") {
        return false;
    }
    ["left", "right"].iter().any(|field| {
        n.child_by_field_name(field)
            .is_some_and(|c| string_concat(c, depth + 1))
    })
}

// List.get and Map.get return the final type argument. Ignore commas within
// nested generics, as in Map<Id, Map<String, Work>>.
fn element_type(ty: &str) -> Option<&str> {
    let ty = ty.trim();
    if let Some(element) = ty.strip_suffix("[]") {
        return Some(element.trim());
    }
    let (container, args) = ty.strip_suffix('>')?.split_once('<')?;
    if eq_ci(container.trim(), "List") {
        return Some(args.trim());
    }
    map_types(ty).map(|(_, value)| value)
}

fn map_types(ty: &str) -> Option<(&str, &str)> {
    let (container, args) = ty.trim().strip_suffix('>')?.split_once('<')?;
    if !eq_ci(container.trim(), "Map") {
        return None;
    }
    let mut depth = 0;
    for (i, c) in args.char_indices() {
        match c {
            '<' => depth += 1,
            '>' => depth -= 1,
            ',' if depth == 0 => return Some((args[..i].trim(), args[i + 1..].trim())),
            _ => {}
        }
    }
    None
}
