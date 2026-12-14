//! Port of PMD's `ApexCRUDViolationRule`.
//!
//! PMD walks the file once and keeps per-file state: variable types, the
//! CRUD checks seen so far (`Schema.sObjectType.X.isY()`,
//! `X.sObjectType.getDescribe().isY()`, ESAPI) and the class's methods. A DML
//! statement, `Database` DML call or SOQL query is reported when no check for
//! its object type was seen before it. Every quirk below mirrors PMD so the
//! findings match; keys are the defining type (nearest type declaration) plus
//! a name as written, compared case-sensitively like PMD's hash maps.
//!
//! The rule runs in the linter's shared pre-order walk, with its state in
//! `Ctx`. PMD does not look inside calls, DML, declarations, assignments or
//! returns; the rule ignores nodes inside the last such node it handled
//! (`skip_until`). PMD visits a class's fields, then its properties, then the
//! rest: fields and properties are mapped when the class is entered.

use std::collections::{HashMap, HashSet};
use std::sync::OnceLock;

use crate::rules::prelude::*;
use tree_sitter::TreeCursor;

pub struct ApexCRUDViolation;

const MESSAGE: &str = "Validate CRUD permission before SOQL/DML operation or enforce user mode";

const IS_CREATEABLE: &str = "isCreateable";
const IS_DELETABLE: &str = "isDeletable";
const IS_UNDELETABLE: &str = "isUndeletable";
const IS_UPDATEABLE: &str = "isUpdateable";
const IS_MERGEABLE: &str = "isMergeable";
const IS_ACCESSIBLE: &str = "isAccessible";
/// Any check on the type will do (SOQL).
const ANY: &str = "ANY";

const TYPE_KINDS: &[&str] = &[
    "class_declaration",
    "interface_declaration",
    "enum_declaration",
    "trigger_declaration",
];
const METHOD_KINDS: &[&str] = &[
    "method_declaration",
    "constructor_declaration",
    "static_initializer",
];

/// Defining type id for keys that PMD builds without one (never matches).
const NO_TYPE: usize = usize::MAX;

/// `(defining type, name)`: PMD's `"Outer.Inner:Name"` strings.
type Key = (usize, String);

impl Rule for ApexCRUDViolation {
    fn meta(&self) -> &'static Meta {
        &Meta {
            code: "AL607",
            name: "ApexCRUDViolation",
            category: Category::Security,
            severity: Severity::Error,
            description: "SOQL queries and DML need a CRUD permission check (or user mode) before them.",
            kinds: &[
                "parser_output",
                "class_declaration",
                "interface_declaration",
                "enum_declaration",
                "trigger_declaration",
                "method_declaration",
                "constructor_declaration",
                "static_initializer",
                "enhanced_for_statement",
                "method_invocation",
                "dml_expression",
                "assignment_expression",
                "local_variable_declaration",
                "field_declaration",
                "formal_parameters",
                "return_statement",
                "object_creation_expression",
            ],
        }
    }

    fn check<'t>(&self, node: Node<'t>, ctx: &mut Ctx<'_, 't>) {
        if node.k() == "parser_output" {
            ctx.crud = may_access_data(ctx.src).then(|| Box::new(CrudState::new(node, ctx)));
            return;
        }
        // Taken out while it runs, so `ctx` can still be borrowed for reports.
        if let Some(mut st) = ctx.crud.take() {
            st.on_node(node, ctx);
            ctx.crud = Some(st);
        }
    }
}

/// False if the source cannot contain DML or SOQL (no `[` and no DML keyword).
fn may_access_data(src: &str) -> bool {
    let s = src.as_bytes();
    s.contains(&b'[')
        || ["insert", "update", "delete", "upsert", "merge"]
            .iter()
            .any(|w| {
                s.windows(w.len())
                    .any(|x| x.eq_ignore_ascii_case(w.as_bytes()))
            })
}

/// The rule's per-file state.
pub(crate) struct CrudState<'t> {
    /// `T:var` -> simple type name.
    vars: HashMap<Key, String>,
    /// `T:Object` -> method names called on its describe result.
    checks: HashMap<Key, Vec<String>>,
    /// `T:Object` -> operation authorized through ESAPI.
    esapi: HashMap<Key, &'static str>,
    /// `T:name:arity` -> method, constructor (`<init>`) or static block
    /// (`<clinit>`), with its defining type.
    methods: HashMap<(usize, String, usize), (Node<'t>, usize)>,
    /// Names in `methods`, to skip calls that cannot resolve.
    method_names: HashSet<String>,
    /// The constructors and static blocks among `methods`.
    ctors: HashMap<(usize, String, usize), (Node<'t>, usize)>,
    /// Enclosing types, methods and for-each loops of the current node, with
    /// their defining types; the root is at the bottom.
    scopes: Vec<(Node<'t>, usize)>,
    /// Nodes that start before this byte are inside a node PMD does not enter.
    skip_until: usize,
    /// `Name = value` arguments of `new X(...)`: not assignments.
    name_values: HashSet<usize>,
}

impl<'t> CrudState<'t> {
    fn new(root: Node<'t>, ctx: &Ctx) -> Self {
        let mut st = CrudState {
            vars: HashMap::new(),
            checks: HashMap::new(),
            esapi: HashMap::new(),
            methods: HashMap::new(),
            method_names: HashSet::new(),
            ctors: HashMap::new(),
            scopes: vec![(root, 0)],
            skip_until: 0,
            name_values: HashSet::new(),
        };
        // An anonymous script: its own methods resolve like a class's.
        st.register_in(root, 0, true, ctx);
        st
    }

    /// Defining type of the current node.
    fn dt(&self) -> usize {
        self.scopes.last().map_or(0, |s| s.1)
    }

    fn skip(&mut self, n: Node) {
        self.skip_until = n.end_byte();
    }

    fn on_node(&mut self, n: Node<'t>, ctx: &mut Ctx) {
        let start = n.start_byte();
        if start < self.skip_until {
            return;
        }
        while self.scopes.len() > 1 && self.scopes.last().is_some_and(|s| s.0.end_byte() <= start) {
            self.scopes.pop();
        }
        match n.k() {
            "class_declaration" => self.enter_class(n, ctx),
            "interface_declaration" | "enum_declaration" | "trigger_declaration" => {
                self.scopes.push((n, n.id()));
            }
            "method_declaration" | "constructor_declaration" | "static_initializer" => {
                self.scopes.push((n, self.dt()));
            }
            "enhanced_for_statement" => {
                if let Some(q) = n.child_by_field_name("value").filter(|v| is_soql(*v)) {
                    self.check_access(q, n, ctx);
                }
                // The loop variable is a declaration in PMD's tree.
                self.map_var(n, ctx);
                self.scopes.push((n, self.dt()));
            }
            "method_invocation" => {
                self.skip(n);
                self.visit_call(n, ctx);
            }
            "dml_expression" => {
                self.skip(n);
                self.visit_dml(n, ctx);
            }
            "assignment_expression" if !self.name_values.contains(&n.id()) => {
                self.skip(n);
                if let Some(q) = first_soql(n, ctx) {
                    self.check_access(q, n, ctx);
                }
            }
            "local_variable_declaration" => {
                self.skip(n);
                self.declarators(n, ctx);
            }
            // Mapped (and checked) when the class was entered.
            "field_declaration" => self.skip(n),
            "formal_parameters" => {
                // Catch parameters are not under `formal_parameters`; PMD does
                // not map them.
                for p in named(n).into_iter().filter(|p| p.k() == "formal_parameter") {
                    self.map_var(p, ctx);
                }
            }
            "return_statement" => {
                self.skip(n);
                if let Some(q) = first_soql(n, ctx) {
                    self.check_access(q, n, ctx);
                }
            }
            "object_creation_expression" if is_key_value(n) => {
                for a in args(n) {
                    if a.k() == "assignment_expression" {
                        self.name_values.insert(a.id());
                    }
                }
            }
            _ => {}
        }
    }

    /// Maps each declarator of a local or field declaration (`decl`), then
    /// checks the first query in it.
    fn declarators(&mut self, decl: Node<'t>, ctx: &mut Ctx) {
        let ty = decl
            .child_by_field_name("type")
            .map(|t| simple_type(&type_text(t, ctx)));
        for d in named(decl)
            .into_iter()
            .filter(|d| d.k() == "variable_declarator")
        {
            if let (Some(ty), Some(name)) = (&ty, d.child_by_field_name("name")) {
                self.vars
                    .insert((self.dt(), ctx.text(name).to_string()), ty.clone());
            }
            if let Some(q) = first_soql(d, ctx) {
                self.check_access(q, decl, ctx);
            }
        }
    }

    /// Maps a parameter or for-each variable (`type` and `name` fields).
    fn map_var(&mut self, n: Node, ctx: &Ctx) {
        if let (Some(t), Some(name)) =
            (n.child_by_field_name("type"), n.child_by_field_name("name"))
        {
            let ty = simple_type(&type_text(t, ctx));
            self.vars
                .insert((self.dt(), ctx.text(name).to_string()), ty);
        }
    }

    fn enter_class(&mut self, class: Node<'t>, ctx: &mut Ctx) {
        if is_test_class(class, ctx) || is_system_level(class, ctx) {
            self.skip(class);
            return;
        }
        self.scopes.push((class, class.id()));
        self.register_in(class, class.id(), false, ctx);
        let Some(body) = class.child_by_field_name("body") else {
            return;
        };
        let members = named(body);
        let is_prop = |m: &Node| named(*m).iter().any(|c| c.k() == "accessor_list");
        for f in members
            .iter()
            .filter(|m| m.k() == "field_declaration" && !is_prop(m))
        {
            self.declarators(*f, ctx);
        }
        for p in members
            .iter()
            .filter(|m| m.k() == "field_declaration" && is_prop(m))
        {
            if let Some(t) = p.child_by_field_name("type") {
                let ty = simple_type(&type_text(t, ctx));
                for d in named(*p)
                    .into_iter()
                    .filter(|c| c.k() == "variable_declarator")
                {
                    if let Some(name) = d.child_by_field_name("name") {
                        self.vars
                            .insert((self.dt(), ctx.text(name).to_string()), ty.clone());
                    }
                }
            }
        }
    }

    /// Registers the methods, constructors and static blocks below `n`; with
    /// `skip_types` (a script), only its own, not those of its types.
    fn register_in(&mut self, n: Node<'t>, dt: usize, skip_types: bool, ctx: &Ctx) {
        let mut c = n.walk();
        for m in n.named_children(&mut c) {
            let is_type = TYPE_KINDS.contains(&m.k());
            if is_type && skip_types {
                continue;
            }
            let params = |m: Node| {
                m.child_by_field_name("parameters").map_or(0, |p| {
                    named(p)
                        .iter()
                        .filter(|x| x.k() == "formal_parameter")
                        .count()
                })
            };
            let entry = match m.k() {
                "method_declaration" => {
                    Some((name_of(m, ctx).unwrap_or("").to_string(), params(m)))
                }
                "constructor_declaration" => Some(("<init>".to_string(), params(m))),
                "static_initializer" => Some(("<clinit>".to_string(), 0)),
                _ => None,
            };
            if let Some((name, arity)) = entry {
                if m.k() == "method_declaration" {
                    self.method_names.insert(name.clone());
                } else {
                    self.ctors.insert((dt, name.clone(), arity), (m, dt));
                }
                self.methods.insert((dt, name, arity), (m, dt));
            }
            // Methods only sit in type bodies: no need to enter their code.
            if is_type || matches!(m.k(), "class_body" | "interface_body" | "enum_body") {
                self.register_in(m, if is_type { m.id() } else { dt }, skip_types, ctx);
            }
        }
    }

    /// The nearest enclosing method, with its defining type.
    fn path_method(&self) -> Option<(Node<'t>, usize)> {
        self.scopes
            .iter()
            .rev()
            .find(|s| METHOD_KINDS.contains(&s.0.k()))
            .copied()
    }

    /// PMD skips checks in test classes and methods. Test classes are
    /// skipped whole, so only the enclosing method can be one.
    fn in_test_method(&self, ctx: &Ctx) -> bool {
        self.path_method()
            .is_some_and(|(m, _)| is_test_method(m, ctx))
    }

    /// PMD's `getFQVariableName` for a variable expression.
    fn fq_var(&self, n: Node, ctx: &Ctx) -> Option<Key> {
        let (names, image) = var_expr(n, ctx)?;
        let name = if names.len() == 1 {
            format!("{}.{image}", names[0])
        } else {
            image.to_string()
        };
        Some((self.dt(), name))
    }

    /// Ancestors of `q`, nearest first, as far as the checks need them: the
    /// path down from `anchor` (the node being handled) plus the scopes.
    fn ancestors(&self, anchor: Node<'t>, q: Node<'t>) -> Vec<Node<'t>> {
        let mut down = vec![anchor];
        let mut cur = anchor;
        while let Some(c) = cur.child_with_descendant(q) {
            if c.id() == q.id() || c.id() == cur.id() {
                break;
            }
            down.push(c);
            cur = c;
        }
        down.reverse();
        down.extend(self.scopes.iter().rev().map(|s| s.0));
        down
    }

    fn visit_call(&mut self, call: Node<'t>, ctx: &mut Ctx) {
        let is_database = call
            .child_by_field_name("object")
            .is_some_and(|o| o.k() == "identifier" && eq_ci(ctx.text(o), "Database"));
        if !is_database {
            let dt = self.dt();
            self.collect(call, dt, ctx);
            return;
        }
        let has_access_level = args(call).iter().any(|a| {
            var_expr(*a, ctx).is_some_and(|(names, _)| match names.as_slice() {
                [a] => eq_ci(a, "AccessLevel"),
                [s, a] => eq_ci(s, "System") && eq_ci(a, "AccessLevel"),
                _ => false,
            })
        });
        if has_access_level {
            return;
        }
        let ops: &[&str] = match call_name(call, ctx).to_ascii_lowercase().as_str() {
            "insert" | "insertasync" | "insertimmediate" => &[IS_CREATEABLE],
            "update" | "updateasync" | "updateimmediate" => &[IS_UPDATEABLE],
            "delete" | "deleteasync" | "deleteimmediate" => &[IS_DELETABLE],
            "undelete" => &[IS_UNDELETABLE],
            "upsert" => &[IS_CREATEABLE, IS_UPDATEABLE],
            "merge" => &[IS_MERGEABLE],
            _ => &[],
        };
        for op in ops {
            self.check_crud(call, &args(call), op, ctx);
        }
    }

    fn visit_dml(&mut self, dml: Node<'t>, ctx: &mut Ctx) {
        // `insert as user` / `as system`: the access mode is explicit.
        if dml.child_by_field_name("security_mode").is_some() {
            return;
        }
        let Some(kind) = named(dml).into_iter().find(|c| c.k() == "dml_type") else {
            return;
        };
        let ops: &[&str] = match ctx.text(kind).to_ascii_lowercase().as_str() {
            "insert" => &[IS_CREATEABLE],
            "update" => &[IS_UPDATEABLE],
            "delete" => &[IS_DELETABLE],
            "undelete" => &[IS_UNDELETABLE],
            "upsert" => &[IS_CREATEABLE, IS_UPDATEABLE],
            "merge" => &[IS_MERGEABLE],
            _ => &[],
        };
        let operands: Vec<Node> = named(dml)
            .into_iter()
            .filter(|c| !matches!(c.k(), "dml_type" | "dml_security_mode"))
            .filter(|c| dml.child_by_field_name("upsert_key") != Some(*c))
            .collect();
        for op in ops {
            self.check_crud(dml, &operands, op, ctx);
        }
    }

    fn add_check(&mut self, key: Key, method: &str) {
        let v = self.checks.entry(key).or_default();
        if !v.iter().any(|m| m == method) {
            v.push(method.to_string());
        }
    }

    /// PMD's `collectCRUDMethodLevelChecks`.
    /// `dt` is the call's defining type.
    fn collect(&mut self, call: Node, dt: usize, ctx: &Ctx) {
        let method = call_name(call, ctx);
        let names = receiver(call, ctx);
        if !names.is_empty() {
            // `Schema.sObjectType.Account.isCreateable()` (case-sensitive).
            if let Some(i) = names
                .windows(2)
                .rposition(|w| w[0] == "Schema" && w[1] == "sObjectType")
                && let Some(obj) = names.get(i + 2)
            {
                self.add_check((dt, obj.to_string()), method);
            }
            return;
        }
        for (m, op) in [
            ("isAuthorizedToView", IS_ACCESSIBLE),
            ("isAuthorizedToCreate", IS_CREATEABLE),
            ("isAuthorizedToUpdate", IS_UPDATEABLE),
            ("isAuthorizedToDelete", IS_DELETABLE),
        ] {
            if eq_ci(method, m) && self.is_esapi(call, ctx) {
                // The first variable argument names the object: `Lead.sObjectType`.
                let first_var = args(call).into_iter().find_map(|a| var_expr(a, ctx));
                if let Some((names, _)) = first_var
                    && names.len() == 1
                {
                    self.esapi.insert((dt, names[0].to_string()), op);
                }
            }
        }
        let Some(nested) = call
            .child_by_field_name("object")
            .filter(|o| o.k() == "method_invocation")
        else {
            return;
        };
        let nested_names = receiver(nested, ctx);
        let nested_name = call_name(nested, ctx);
        if !eq_ci(nested_name, "getDescribe") {
            return;
        }
        if nested_names.last().is_some_and(|l| eq_ci(l, "sObjectType")) {
            // `Account.sObjectType.getDescribe().isCreateable()`
            self.add_check((dt, nested_names[0].to_string()), method);
        } else if let Some(get) = nested
            .child_by_field_name("object")
            .filter(|o| o.k() == "method_invocation" && eq_ci(call_name(*o, ctx), "getSObjectType"))
        {
            // `Account.getSObjectType().getDescribe().isCreateable()`
            if let Some(obj) = receiver(get, ctx).first() {
                self.add_check((dt, obj.to_string()), method);
            }
        }
    }

    /// `ESAPI.accessController().<method>(...)`.
    fn is_esapi(&self, call: Node, ctx: &Ctx) -> bool {
        call.child_by_field_name("object")
            .filter(|o| {
                o.k() == "method_invocation" && eq_ci(call_name(*o, ctx), "accessController")
            })
            .and_then(|ac| ac.child_by_field_name("object"))
            .is_some_and(|o| o.k() == "identifier" && eq_ci(ctx.text(o), "ESAPI"))
    }

    /// PMD's `checkForCRUD` for a DML statement or `Database` call.
    fn check_crud(&mut self, node: Node<'t>, operands: &[Node<'t>], op: &str, ctx: &mut Ctx) {
        for (c, dt) in self.prev_calls(node, ctx) {
            self.collect(c, dt, ctx);
        }
        if self.in_test_method(ctx) {
            return;
        }
        self.check_inline(node, operands, op, ctx);
        if let Some(v) = operands.iter().find(|o| var_expr(**o, ctx).is_some())
            && let Some(ty) = self.fq_var(*v, ctx).and_then(|k| self.vars.get(&k))
        {
            let key = (self.dt(), ty.clone());
            self.validate(node, op, &key, None, ctx);
        }
        if let Some(list) = operands
            .iter()
            .find_map(|o| list_literal(*o).map(|v| (*o, v)))
        {
            self.check_inline(list.0, &named(list.1), op, ctx);
        }
    }

    /// `new X(Name = ...)` and `new X()` among the operands.
    fn check_inline(&mut self, at: Node, operands: &[Node], op: &str, ctx: &mut Ctx) {
        for pred in [is_key_value as fn(Node) -> bool, is_new_object] {
            if let Some(o) = operands.iter().find(|o| pred(**o))
                && let Some(t) = o.child_by_field_name("type")
            {
                let key = (self.dt(), type_text(t, ctx));
                self.validate(at, op, &key, None, ctx);
            }
        }
    }

    /// PMD's `validateCRUDCheckPresent`; returns whether it reported.
    fn validate(&self, at: Node, op: &str, key: &Key, soql: Option<Node>, ctx: &mut Ctx) -> bool {
        let report = match self.checks.get(key) {
            None => {
                let esapi_ok = self.esapi.get(key).is_some_and(|v| op == ANY || *v == op);
                !esapi_ok && !soql.is_some_and(|q| security_mode(q, ctx))
            }
            Some(done) => op != ANY && !done.iter().any(|m| eq_ci(m, op)),
        };
        if report {
            ctx.report(at, MESSAGE);
        }
        report
    }

    /// PMD's `checkForAccessibility` for a SOQL query.
    /// PMD's `checkForAccessibility` for a SOQL query inside `anchor`.
    fn check_access(&mut self, q: Node<'t>, anchor: Node<'t>, ctx: &mut Ctx) {
        let dt = self.dt();
        let types: Vec<Key> = from_types(query_text(q, ctx))
            .into_iter()
            .map(|t| (dt, t.to_string()))
            .collect();
        for (c, cdt) in self.prev_calls(q, ctx) {
            self.collect(c, cdt, ctx);
        }
        if self.in_test_method(ctx) {
            return;
        }
        let up = self.ancestors(anchor, q);
        // Validates every FROM type, or `fallback` when the query names none.
        let run = |st: &Self, fallback: Key, ctx: &mut Ctx| -> bool {
            if types.is_empty() {
                st.validate(q, ANY, &fallback, Some(q), ctx)
            } else {
                types
                    .iter()
                    .fold(false, |acc, t| st.validate(q, ANY, t, Some(q), ctx) | acc)
            }
        };
        // The nearest local variable declarator in `up[from..]`, keyed by its type.
        let local_decl = |from: usize, ctx: &Ctx| -> Option<Key> {
            (from..up.len().saturating_sub(1)).find_map(|i| {
                let (d, decl) = (up[i], up[i + 1]);
                (d.k() == "variable_declarator" && decl.k() == "local_variable_declaration").then(
                    || {
                        let ty = decl
                            .child_by_field_name("type")
                            .map_or(String::new(), |t| simple_type(&type_text(t, ctx)));
                        (dt, ty)
                    },
                )
            })
        };
        if let Some(key) = local_decl(0, ctx)
            && run(self, key, ctx)
        {
            return;
        }
        let assignment = up
            .iter()
            .find(|a| a.k() == "assignment_expression" && !self.name_values.contains(&a.id()));
        if let Some(a) = assignment {
            let var = ["left", "right"]
                .iter()
                .filter_map(|f| a.child_by_field_name(f))
                .find(|v| var_expr(*v, ctx).is_some());
            if let Some(ty) = var
                .and_then(|v| self.fq_var(v, ctx))
                .and_then(|k| self.vars.get(&k))
                && run(self, (NO_TYPE, ty.clone()), ctx)
            {
                return;
            }
        }
        if up.iter().any(|a| a.k() == "return_statement") {
            let ret = self
                .path_method()
                .and_then(|(m, mdt)| {
                    m.child_by_field_name("type")
                        .map(|t| (mdt, type_text(t, ctx)))
                })
                .unwrap_or((NO_TYPE, String::new()));
            if run(self, ret, ctx) {
                return;
            }
        }
        if let Some(i) = up.iter().position(|a| a.k() == "enhanced_for_statement") {
            let reported = if types.is_empty() {
                local_decl(i + 1, ctx).is_some_and(|key| run(self, key, ctx))
            } else {
                run(self, (NO_TYPE, String::new()), ctx)
            };
            if reported {
                return;
            }
        }
        if let Some(fd) = up.iter().find(|a| a.k() == "field_declaration") {
            let ty = fd
                .child_by_field_name("type")
                .map_or(String::new(), |t| simple_type(&type_text(t, ctx)));
            run(self, (dt, ty), ctx);
        }
    }

    /// PMD's `getPreviousMethodCalls`: calls in local methods invoked before
    /// `node` in its method, plus every call in constructors and static blocks,
    /// resolved one more level.
    fn prev_calls(&self, node: Node<'t>, ctx: &Ctx) -> Vec<(Node<'t>, usize)> {
        let mut calls = Calls::default();
        let Some((outer, dt)) = self.path_method() else {
            return Vec::new();
        };
        // A method's calls share its defining type (Apex has no local classes).
        if let Some(body) = method_body(outer) {
            let mut cursor = body.walk();
            self.eval_block(node, body, dt, &mut calls, &mut cursor, ctx);
        }
        for (m, mdt) in self.ctors.values() {
            calls.extend_calls(*m, *mdt);
        }
        for (c, cdt) in calls.list.clone() {
            if c != node
                && let Some((m, mdt)) = self.resolve(c, cdt, ctx)
            {
                calls.extend_calls(m, mdt);
            }
        }
        calls.list
    }

    fn eval_block(
        &self,
        node: Node<'t>,
        block: Node<'t>,
        dt: usize,
        calls: &mut Calls<'t>,
        cursor: &mut TreeCursor<'t>,
        ctx: &Ctx,
    ) {
        for n in named(block) {
            if n.k() == "if_statement" {
                let mut blocks = Vec::new();
                for_each_descendant(n, false, |b| {
                    if b.k() == "block" {
                        blocks.push(b);
                    }
                });
                for b in blocks {
                    self.eval_block(node, b, dt, calls, cursor, ctx);
                }
            }
            // In PMD's tree a DML statement is the statement itself, so it is
            // not among its own descendants.
            let stmt = match n.named_child(0) {
                Some(e) if n.k() == "expression_statement" && e.k() == "dml_expression" => e,
                _ => n,
            };
            let holds_node =
                stmt.start_byte() <= node.start_byte() && node.end_byte() <= stmt.end_byte();
            if holds_node && first_desc(cursor, stmt, |d| same_class(d, node, ctx)) == Some(node) {
                break;
            }
            if self.may_call_local(ctx.text(stmt))
                && let Some(c) = first_desc(cursor, stmt, |d| d.k() == "method_invocation")
                && c != node
                && let Some((m, mdt)) = self.resolve(c, dt, ctx)
            {
                calls.extend_calls(m, mdt);
            }
        }
    }

    /// False if `text` has no `name(` for a method of this file, so its first
    /// call cannot resolve (cheaper than finding that call in the tree).
    fn may_call_local(&self, text: &str) -> bool {
        let s = text.as_bytes();
        s.iter().enumerate().any(|(i, &b)| {
            if b != b'(' {
                return false;
            }
            let mut end = i;
            while end > 0 && s[end - 1].is_ascii_whitespace() {
                end -= 1;
            }
            let mut start = end;
            while start > 0 && (s[start - 1].is_ascii_alphanumeric() || s[start - 1] == b'_') {
                start -= 1;
            }
            start < end && self.method_names.contains(&text[start..end])
        })
    }

    /// The local method a call names: `T:name:argCount`, receiver ignored.
    fn resolve(&self, call: Node, dt: usize, ctx: &Ctx) -> Option<(Node<'t>, usize)> {
        let name = call_name(call, ctx);
        if !self.method_names.contains(name) {
            return None;
        }
        let arity = call.child_by_field_name("arguments").map_or(0, |l| {
            let mut c = l.walk();
            l.named_children(&mut c).filter(|a| !is_comment(*a)).count()
        });
        let key = (dt, name.to_string(), arity);
        self.methods.get(&key).copied()
    }
}

/// `Node::kind` measures and validates the C string on every call; this rule
/// asks for kinds on every node, so it reads them from a table by kind id.
trait FastKind {
    fn k(&self) -> &'static str;
}

impl FastKind for Node<'_> {
    fn k(&self) -> &'static str {
        static NAMES: OnceLock<Vec<String>> = OnceLock::new();
        let names = NAMES.get_or_init(|| {
            let lang = crate::language();
            (0..lang.node_kind_count() as u16)
                .map(|id| lang.node_kind_for_id(id).unwrap_or("").to_string())
                .collect()
        });
        names
            .get(usize::from(self.kind_id()))
            .map_or("", String::as_str)
    }
}

/// The first node below `n` (pre-order) matching `pred`, walked with a
/// reused cursor (`Node::walk` allocates).
fn first_desc<'t>(
    c: &mut TreeCursor<'t>,
    n: Node<'t>,
    pred: impl Fn(Node<'t>) -> bool,
) -> Option<Node<'t>> {
    c.reset(n);
    if !c.goto_first_child() {
        return None;
    }
    loop {
        let d = c.node();
        if pred(d) {
            return Some(d);
        }
        if c.goto_first_child() {
            continue;
        }
        loop {
            if c.goto_next_sibling() {
                break;
            }
            if !c.goto_parent() || c.node().id() == n.id() {
                return None;
            }
        }
    }
}

fn is_soql(n: Node) -> bool {
    n.k() == "query_expression" && n.named_child(0).is_some_and(|b| b.k() == "soql_query_body")
}

/// The first query below `n`. Queries are bracketed, so text without `[`
/// needs no tree search.
fn first_soql<'t>(n: Node<'t>, ctx: &Ctx) -> Option<Node<'t>> {
    if !ctx.text(n).contains('[') {
        return None;
    }
    let mut c = n.walk();
    first_desc(&mut c, n, is_soql)
}

/// Type text without whitespace, as PMD prints it.
fn type_text(t: Node, ctx: &Ctx) -> String {
    ctx.text(t).chars().filter(|c| !c.is_whitespace()).collect()
}

/// PMD's `getSimpleType`: `List<X>` and `List<List<X>>` become `X`.
fn simple_type(t: &str) -> String {
    for prefix in ["list<list<", "list<"] {
        if t.len() > prefix.len() && t[..prefix.len()].eq_ignore_ascii_case(prefix) {
            let r = &t[prefix.len()..];
            if r.len() > 2 && r.ends_with(">>") {
                return r[..r.len() - 2].to_string();
            }
            if r.len() > 1 && r.ends_with('>') {
                return r[..r.len() - 1].to_string();
            }
        }
    }
    t.to_string()
}

/// Names of a reference chain `a.b.c` (`this` contributes nothing).
fn chain<'a>(n: Node, ctx: &Ctx<'a, '_>) -> Option<Vec<&'a str>> {
    match n.k() {
        "identifier" => Some(vec![ctx.text(n)]),
        "this" => Some(Vec::new()),
        "field_access" => {
            let mut v = chain(n.child_by_field_name("object")?, ctx)?;
            v.push(ctx.text(n.child_by_field_name("field")?));
            Some(v)
        }
        _ => None,
    }
}

/// Receiver names of a call (PMD's `ReferenceExpression.getNames()`).
fn receiver<'a>(call: Node, ctx: &Ctx<'a, '_>) -> Vec<&'a str> {
    call.child_by_field_name("object")
        .and_then(|o| chain(o, ctx))
        .unwrap_or_default()
}

/// A `VariableExpression`: `(qualifier names, name)`.
fn var_expr<'a>(n: Node, ctx: &Ctx<'a, '_>) -> Option<(Vec<&'a str>, &'a str)> {
    match n.k() {
        "identifier" => Some((Vec::new(), ctx.text(n))),
        "field_access" => {
            let names = n
                .child_by_field_name("object")
                .and_then(|o| chain(o, ctx))
                .unwrap_or_default();
            Some((names, ctx.text(n.child_by_field_name("field")?)))
        }
        _ => None,
    }
}

fn call_name<'a>(call: Node, ctx: &Ctx<'a, '_>) -> &'a str {
    call.child_by_field_name("name").map_or("", |n| ctx.text(n))
}

/// `new X(Name = ...)`.
fn is_key_value(n: Node) -> bool {
    n.k() == "object_creation_expression"
        && args(n).iter().any(|a| a.k() == "assignment_expression")
}

/// `new X()` / `new X(a, b)`; collections are list/set/map inits instead.
fn is_new_object(n: Node) -> bool {
    n.k() == "object_creation_expression"
        && !is_key_value(n)
        && n.child_by_field_name("type")
            .is_some_and(|t| t.k() != "generic_type")
}

/// `new List<X>{...}` / `new X[]{...}`.
fn list_literal(n: Node) -> Option<Node> {
    (n.k() == "array_creation_expression")
        .then(|| n.child_by_field_name("value"))
        .flatten()
}

fn named<'t>(n: Node<'t>) -> Vec<Node<'t>> {
    let mut c = n.walk();
    n.named_children(&mut c)
        .filter(|x| !is_comment(*x))
        .collect()
}

/// Query text without the brackets.
fn query_text<'a>(q: Node, ctx: &Ctx<'a, '_>) -> &'a str {
    let t = ctx.text(q);
    t.strip_prefix('[')
        .unwrap_or(t)
        .strip_suffix(']')
        .unwrap_or(t)
}

fn is_java_space(b: u8) -> bool {
    matches!(b, b' ' | b'\t' | b'\n' | 0x0b | 0x0c | b'\r')
}

fn is_word(b: u8) -> bool {
    b.is_ascii_alphanumeric() || b == b'_'
}

fn at_ci(s: &[u8], i: usize, word: &str) -> bool {
    s.len() >= i + word.len() && s[i..i + word.len()].eq_ignore_ascii_case(word.as_bytes())
}

/// Every `FROM <word>` (PMD's `[\S|\s]+?FROM[\s]+?(\w+)`, found repeatedly).
fn from_types(q: &str) -> Vec<&str> {
    let s = q.as_bytes();
    let mut out: Vec<&str> = Vec::new();
    let mut start = 0;
    let mut i = 1;
    while i < s.len() {
        if i > start && at_ci(s, i, "FROM") {
            let mut j = i + 4;
            while j < s.len() && is_java_space(s[j]) {
                j += 1;
            }
            let w = j;
            while j < s.len() && is_word(s[j]) {
                j += 1;
            }
            if w > i + 4 && j > w {
                if !out.contains(&&q[w..j]) {
                    out.push(&q[w..j]);
                }
                start = j;
                i = j + 1;
                continue;
            }
        }
        i += 1;
    }
    out
}

/// PMD's `(?is).*[^']\s*WITH\s+<MODE>\s*[^']*` (no quote after the clause).
fn with_mode(q: &str, mode: &str) -> bool {
    let s = q.as_bytes();
    (1..s.len()).any(|p| {
        if s[p - 1] == b'\'' || !at_ci(s, p, "WITH") {
            return false;
        }
        let mut j = p + 4;
        let ws = j;
        while j < s.len() && is_java_space(s[j]) {
            j += 1;
        }
        j > ws && at_ci(s, j, mode) && !s[j + mode.len()..].contains(&b'\'')
    })
}

fn security_mode(q: Node, ctx: &Ctx) -> bool {
    let t = query_text(q, ctx);
    ["SECURITY_ENFORCED", "USER_MODE", "SYSTEM_MODE"]
        .iter()
        .any(|m| with_mode(t, m))
}

fn method_body(m: Node) -> Option<Node> {
    m.child_by_field_name("body")
        .or_else(|| named(m).into_iter().find(|c| c.k() == "block"))
}

/// True if `d` is the same PMD node class as `node`.
fn same_class(d: Node, node: Node, ctx: &Ctx) -> bool {
    match node.k() {
        "dml_expression" => {
            d.k() == "dml_expression" && {
                let ty = |n: Node| {
                    named(n)
                        .into_iter()
                        .find(|c| c.k() == "dml_type")
                        .map(|t| ctx.text(t).to_ascii_lowercase())
                };
                ty(d) == ty(node)
            }
        }
        "query_expression" => is_soql(d),
        k => d.k() == k,
    }
}

/// Insertion-ordered set of calls.
#[derive(Default)]
struct Calls<'t> {
    list: Vec<(Node<'t>, usize)>,
    seen: HashSet<usize>,
}

impl<'t> Calls<'t> {
    /// Adds every call inside `m`.
    fn extend_calls(&mut self, m: Node<'t>, dt: usize) {
        for_each_descendant(m, false, |c| {
            if c.k() == "method_invocation" && self.seen.insert(c.id()) {
                self.list.push((c, dt));
            }
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn simple_types() {
        assert_eq!(simple_type("List<Account>"), "Account");
        assert_eq!(simple_type("list<list<Account>>"), "Account");
        assert_eq!(simple_type("Set<Account>"), "Set<Account>");
        assert_eq!(simple_type("Account"), "Account");
    }

    #[test]
    fn from_clause_types() {
        assert_eq!(
            from_types(
                "SELECT Id, (SELECT Id FROM Contacts) FROM Account WHERE Name = 'from Case'"
            ),
            ["Contacts", "Account", "Case"]
        );
        assert!(from_types("FROM Account").is_empty());
    }

    #[test]
    fn security_modes() {
        assert!(with_mode("SELECT Id FROM A WITH USER_MODE", "USER_MODE"));
        assert!(with_mode(
            "SELECT Id FROM A with  security_enforced LIMIT 1",
            "SECURITY_ENFORCED"
        ));
        assert!(!with_mode(
            "SELECT Id FROM A WITH USER_MODE WHERE x = 'a'",
            "USER_MODE"
        ));
        assert!(!with_mode(
            "SELECT Id FROM A WHERE x = 'WITH USER_MODE",
            "USER_MODE"
        ));
    }
}
