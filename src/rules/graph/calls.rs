//! Project-local method effects. Propagate one shortest witness backwards per
//! effect, then replay structured branches at the caller without inlining.
use super::*;
use std::collections::{BTreeMap, VecDeque};

#[derive(Clone, PartialEq, Eq, PartialOrd, Ord)]
struct Key(String, String, usize);

fn key(owner: &str, method: Node, ctx: &Ctx) -> Option<Key> {
    Some(Key(
        owner.to_owned(),
        name_of(method, ctx)?.to_ascii_lowercase(),
        crate::project::arity(method),
    ))
}

#[derive(Clone, Copy, PartialEq)]
pub(super) enum Effect {
    Database,
    Schema,
}

#[derive(Clone, PartialEq)]
enum Target {
    Direct(Effect, &'static str),
    Call(Key),
}

#[derive(Clone, PartialEq)]
struct Site {
    start: usize,
    end: usize,
    line: usize,
    target: Target,
}

#[derive(Clone, PartialEq)]
enum Step {
    Operation(Site),
    Choice(Vec<Step>, Vec<Step>),
    Loop(Vec<Step>),
    Exit,
}

// Resolve only declarations visible at this call. Locals in a sibling
// block must not shadow a class or bind a different receiver.
struct Scope<'a> {
    owner: &'a str,
    bindings: Vec<(&'a str, &'a str)>,
}

impl<'a> Scope<'a> {
    fn bind(&mut self, decl: Node, ctx: &Ctx<'a, '_>) {
        let Some(ty) = decl.child_by_field_name("type") else {
            return;
        };
        let mut add = |n| {
            if let Some(name) = name_of(n, ctx) {
                self.bindings.push((name, ctx.text(ty)));
            }
        };
        if decl.kind() == "local_variable_declaration" {
            let mut c = decl.walk();
            for var in decl.children_by_field_name("declarator", &mut c) {
                add(var);
            }
        } else {
            add(decl);
        }
    }
}

fn invocation(n: Node, scope: &Scope, ctx: &Ctx) -> Option<Target> {
    let method = name_of(n, ctx)?.to_ascii_lowercase();
    let receiver = n
        .child_by_field_name("object")
        .map(|obj| ctx.text(obj).to_ascii_lowercase());
    if let Some(name) = receiver.as_deref()
        && let Some((_, ty)) = scope.bindings.iter().rev().find(|(k, _)| eq_ci(k, name))
    {
        return Some(Target::Call(Key(
            ty.to_ascii_lowercase(),
            method,
            args(n).len(),
        )));
    }
    let class = match receiver.as_deref() {
        None | Some("this") => scope.owner,
        Some("database" | "system.database")
            if DATABASE_DML.contains(&method.as_str())
                || matches!(
                    method.as_str(),
                    "query"
                        | "querywithbinds"
                        | "countquery"
                        | "countquerywithbinds"
                        | "getquerylocator"
                        | "getquerylocatorwithbinds"
                ) =>
        {
            return Some(Target::Direct(Effect::Database, "Database"));
        }
        Some("schema" | "system.schema")
            if matches!(method.as_str(), "getglobaldescribe" | "describesobjects") =>
        {
            return Some(Target::Direct(Effect::Schema, "Schema"));
        }
        Some(class) => class,
    };
    Some(Target::Call(Key(class.to_owned(), method, args(n).len())))
}

fn steps<'a>(n: Node, scope: &mut Scope<'a>, ctx: &Ctx<'a, '_>, out: &mut Vec<Step>) {
    let mut c = n.walk();
    let mut block = |field| {
        let mut result = Vec::new();
        if let Some(child) = n.child_by_field_name(field) {
            steps(child, scope, ctx, &mut result);
        }
        result
    };
    match n.kind() {
        "block" => {
            let before = scope.bindings.len();
            for child in n.named_children(&mut c) {
                steps(child, scope, ctx, out);
                if matches!(out.last(), Some(Step::Exit)) {
                    break;
                }
            }
            scope.bindings.truncate(before);
            return;
        }
        "local_variable_declaration" => scope.bind(n, ctx),
        "if_statement" | "ternary_expression" => {
            out.extend(block("condition"));
            out.push(Step::Choice(block("consequence"), block("alternative")));
            return;
        }
        kind if LOOPS.contains(&kind) => {
            let before = scope.bindings.len();
            let mut repeated = Vec::new();
            for (i, child) in n.children(&mut c).enumerate() {
                let field = n.field_name_for_child(i as u32);
                let once = if kind == "enhanced_for_statement" {
                    field != Some("body")
                } else {
                    field == Some("init")
                };
                steps(child, scope, ctx, if once { out } else { &mut repeated });
            }
            scope.bindings.truncate(before);
            out.push(Step::Loop(repeated));
            return;
        }
        _ => {}
    }
    for child in n.named_children(&mut c) {
        steps(child, scope, ctx, out);
        if matches!(out.last(), Some(Step::Exit)) {
            return;
        }
    }
    let target = match n.kind() {
        "query_expression" => Target::Direct(Effect::Database, "query"),
        "dml_expression" => Target::Direct(Effect::Database, "DML"),
        "method_invocation" => {
            let Some(t) = invocation(n, scope, ctx) else {
                return;
            };
            t
        }
        "return_statement" | "throw_statement" => {
            out.push(Step::Exit);
            return;
        }
        _ => return,
    };
    out.push(Step::Operation(Site {
        start: n.start_byte(),
        end: n.end_byte(),
        line: n.start_position().row + 1,
        target,
    }));
}

#[derive(Default, Clone, PartialEq)]
pub(super) struct Calls {
    // None marks ambiguous overloads.
    bodies: BTreeMap<Key, Option<Vec<Step>>>,
    database: BTreeMap<Key, Site>,
    schema: BTreeMap<Key, Site>,
}

impl Calls {
    fn insert(&mut self, k: Key, body: Option<Vec<Step>>) {
        self.bodies
            .entry(k)
            .and_modify(|v| *v = None)
            .or_insert(body);
    }
    pub(super) fn merge(&mut self, other: Self) {
        for (k, body) in other.bodies {
            self.insert(k, body);
        }
    }
    pub(super) fn record(&mut self, ty: Node, owner: &str, ctx: &Ctx) {
        if ty.kind() != "class_declaration" || is_test_class(ty, ctx) {
            return;
        }
        let Some(body) = ty.child_by_field_name("body") else {
            return;
        };
        let mut c = body.walk();
        for method in body.named_children(&mut c) {
            if method.kind() != "method_declaration" {
                continue;
            }
            if method.has_error() || is_test_method(method, ctx) {
                continue;
            }
            if let (Some(k), Some(b)) =
                (key(owner, method, ctx), method.child_by_field_name("body"))
            {
                let mut result = Vec::new();
                let mut scope = Scope {
                    owner,
                    bindings: Vec::new(),
                };
                if let Some(params) = method.child_by_field_name("parameters") {
                    let mut cursor = params.walk();
                    for param in params.named_children(&mut cursor) {
                        scope.bind(param, ctx);
                    }
                }
                steps(b, &mut scope, ctx, &mut result);
                self.insert(k, Some(result));
            }
        }
    }
    pub(super) fn finish(&mut self, unique: &HashMap<String, bool>) {
        self.bodies.retain(|k, _| unique.get(&k.0) == Some(&true));
        let mut incoming: BTreeMap<&Key, Vec<(&Key, &Site)>> = BTreeMap::new();
        self.database.clear();
        self.schema.clear();
        for (key, body) in &self.bodies {
            let mut sites = Vec::new();
            reachable(body.as_deref().unwrap_or_default(), &mut sites);
            for site in sites {
                match &site.target {
                    Target::Call(dest) => incoming.entry(dest).or_default().push((key, site)),
                    Target::Direct(effect, _) => {
                        let map = match effect {
                            Effect::Database => &mut self.database,
                            Effect::Schema => &mut self.schema,
                        };
                        map.entry(key.clone()).or_insert_with(|| site.clone());
                    }
                }
            }
        }
        for map in [&mut self.database, &mut self.schema] {
            let mut queue: VecDeque<_> = map.keys().cloned().collect();
            while let Some(k) = queue.pop_front() {
                if let Some(callers) = incoming.get(&k) {
                    for &(caller, site) in callers {
                        if let std::collections::btree_map::Entry::Vacant(entry) =
                            map.entry(caller.clone())
                        {
                            entry.insert(site.clone());
                            queue.push_back(caller.clone());
                        }
                    }
                }
            }
        }
    }
}

// Return whether any path continues beyond this block.
fn reachable<'a>(body: &'a [Step], sites: &mut Vec<&'a Site>) -> bool {
    for step in body {
        match step {
            Step::Operation(s) => sites.push(s),
            Step::Loop(b) => {
                reachable(b, sites);
            }
            Step::Choice(a, b) => {
                let left = reachable(a, sites);
                let right = reachable(b, sites);
                if !left && !right {
                    return false;
                }
            }
            Step::Exit => return false,
        }
    }
    true
}

struct Analysis<'a> {
    key: &'a Key,
    effect: Effect,
    paths: &'a BTreeMap<Key, Site>,
    findings: Vec<(&'a Site, Option<&'a Site>)>,
}

impl<'a> Analysis<'a> {
    fn trace(&self, mut site: &'a Site) -> String {
        let mut key = self.key;
        let mut path = Vec::new();
        loop {
            path.push(format!("{}.{}:{}", key.0, key.1, site.line));
            match &site.target {
                Target::Direct(_, name) => {
                    path.push(name.to_string());
                    break;
                }
                Target::Call(next) => {
                    key = next;
                    site = &self.paths[next];
                }
            }
        }
        path.join(" -> ")
    }

    // Outer Option is reachability. Inner Option is the first lookup on a
    // continuing path, so a returning branch cannot taint its sibling.
    fn walk(
        &mut self,
        body: &'a [Step],
        in_loop: bool,
        mut prior: Option<&'a Site>,
    ) -> Option<Option<&'a Site>> {
        for step in body {
            match step {
                Step::Exit => return None,
                Step::Choice(a, b) => {
                    let left = self.walk(a, in_loop, prior);
                    let right = self.walk(b, in_loop, prior);
                    prior = match (left, right) {
                        (Some(x), Some(y)) => x.or(y),
                        (x, y) => x.or(y)?,
                    };
                }
                Step::Loop(b) => {
                    if let Some(next) = self.walk(b, true, prior) {
                        prior = next;
                    }
                }
                Step::Operation(site) => {
                    let applies = match &site.target {
                        Target::Direct(e, _) => self.effect == *e,
                        Target::Call(key) => self.paths.contains_key(key),
                    };
                    if !applies {
                        continue;
                    }
                    if in_loop || prior.is_some() {
                        self.findings.push((site, prior));
                    }
                    if self.effect == Effect::Schema {
                        prior = Some(site);
                    }
                }
            }
        }
        Some(prior)
    }
}

pub(super) fn check(method: Node, ctx: &mut Ctx, effect: Effect, message: &str) {
    let Some(graph) = ctx.project.and_then(|p| p.graph.as_deref()) else {
        return;
    };
    let Some(ty) = ancestors(method).find(|n| TYPE_DECLS.contains(&n.kind())) else {
        return;
    };
    if ancestors(ty).any(|n| TYPE_DECLS.contains(&n.kind())) {
        return;
    }
    let Some(owner) = name_of(ty, ctx) else {
        return;
    };
    let Some(k) = key(&owner.to_ascii_lowercase(), method, ctx) else {
        return;
    };
    let calls = &graph.calls;
    let Some(Some(body)) = calls.bodies.get(&k) else {
        return;
    };
    let paths = match effect {
        Effect::Database => &calls.database,
        Effect::Schema => &calls.schema,
    };
    let mut analysis = Analysis {
        key: &k,
        effect,
        paths,
        findings: Vec::new(),
    };
    analysis.walk(body, false, None);
    for &(site, prior) in &analysis.findings {
        if let Some(node) = method.named_descendant_for_byte_range(site.start, site.end) {
            let cause = prior.map_or_else(|| "Loop".to_owned(), |s| analysis.trace(s));
            ctx.report(
                node,
                format!("{message} {cause} -> {}", analysis.trace(site)),
            );
        }
    }
}
