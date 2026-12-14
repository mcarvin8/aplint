//! Port of PMD's `ApexCRUDViolationRule`.
//!
//! PMD walks the file once, in its own order, and keeps per-file state:
//! variable types, the CRUD checks seen so far (`Schema.sObjectType.X.isY()`,
//! `X.sObjectType.getDescribe().isY()`, ESAPI) and the class's methods. A DML
//! statement, `Database` DML call or SOQL query is reported when no check for
//! its object type was seen before it. Every quirk below mirrors PMD so the
//! findings match; keys are the defining type (nearest type declaration) plus
//! a name as written, compared case-sensitively like PMD's hash maps.

use std::collections::{HashMap, HashSet};

use crate::rules::prelude::*;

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
            kinds: &["parser_output"],
        }
    }

    fn check(&self, node: Node, ctx: &mut Ctx) {
        let mut st = State::default();
        // An anonymous script: its own methods resolve like a class's.
        st.register_methods(node, ctx);
        st.visit_children(node, ctx);
    }
}

#[derive(Default)]
struct State<'t> {
    /// `T:var` -> simple type name.
    vars: HashMap<Key, String>,
    /// `T:Object` -> method names called on its describe result.
    checks: HashMap<Key, Vec<String>>,
    /// `T:Object` -> operation authorized through ESAPI.
    esapi: HashMap<Key, &'static str>,
    /// `T:name:arity` -> method, constructor (`<init>`) or static block (`<clinit>`).
    methods: HashMap<(usize, String, usize), Node<'t>>,
}

/// Id of the type declaration that contains `n` (or `n` itself).
fn dt(n: Node) -> usize {
    std::iter::once(n)
        .chain(ancestors(n))
        .find(|a| TYPE_KINDS.contains(&a.kind()))
        .map_or(0, |a| a.id())
}

fn first_desc<'t>(n: Node<'t>, pred: impl Fn(Node<'t>) -> bool) -> Option<Node<'t>> {
    let mut found = None;
    any_descendant(n, false, |d| {
        if pred(d) {
            found = Some(d);
            true
        } else {
            false
        }
    });
    found
}

fn is_soql(n: Node) -> bool {
    n.kind() == "query_expression"
        && n.named_child(0)
            .is_some_and(|b| b.kind() == "soql_query_body")
}

fn first_soql(n: Node) -> Option<Node> {
    first_desc(n, is_soql)
}

/// `Name = 'x'` inside `new Account(...)` is a name/value pair, not an assignment.
fn is_assignment(n: Node) -> bool {
    n.kind() == "assignment_expression"
        && !n.parent().is_some_and(|p| {
            p.kind() == "argument_list"
                && p.parent()
                    .is_some_and(|g| g.kind() == "object_creation_expression")
        })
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
fn chain<'a>(n: Node, ctx: &Ctx<'a>) -> Option<Vec<&'a str>> {
    match n.kind() {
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
fn receiver<'a>(call: Node, ctx: &Ctx<'a>) -> Vec<&'a str> {
    call.child_by_field_name("object")
        .and_then(|o| chain(o, ctx))
        .unwrap_or_default()
}

/// A `VariableExpression`: `(qualifier names, name)`.
fn var_expr<'a>(n: Node, ctx: &Ctx<'a>) -> Option<(Vec<&'a str>, &'a str)> {
    match n.kind() {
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

/// PMD's `getFQVariableName` for a variable expression.
fn fq_var(n: Node, ctx: &Ctx) -> Option<Key> {
    let (names, image) = var_expr(n, ctx)?;
    let name = if names.len() == 1 {
        format!("{}.{image}", names[0])
    } else {
        image.to_string()
    };
    Some((dt(n), name))
}

fn call_name<'a>(call: Node, ctx: &Ctx<'a>) -> &'a str {
    call.child_by_field_name("name").map_or("", |n| ctx.text(n))
}

/// `new X(Name = ...)`.
fn is_key_value(n: Node) -> bool {
    n.kind() == "object_creation_expression"
        && args(n).iter().any(|a| a.kind() == "assignment_expression")
}

/// `new X()` / `new X(a, b)`; collections are list/set/map inits instead.
fn is_new_object(n: Node) -> bool {
    n.kind() == "object_creation_expression"
        && !is_key_value(n)
        && n.child_by_field_name("type")
            .is_some_and(|t| t.kind() != "generic_type")
}

/// `new List<X>{...}` / `new X[]{...}`.
fn list_literal(n: Node) -> Option<Node> {
    (n.kind() == "array_creation_expression")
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
fn query_text<'a>(q: Node, ctx: &Ctx<'a>) -> &'a str {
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

/// True inside a test class or test method.
fn in_test(n: Node, ctx: &Ctx) -> bool {
    enclosing(n, &["class_declaration"]).is_some_and(|c| is_test_class(c, ctx))
        || enclosing(n, METHOD_KINDS).is_some_and(|m| is_test_method(m, ctx))
}

fn method_body(m: Node) -> Option<Node> {
    m.child_by_field_name("body")
        .or_else(|| named(m).into_iter().find(|c| c.kind() == "block"))
}

impl<'t> State<'t> {
    fn visit(&mut self, n: Node<'t>, ctx: &mut Ctx) {
        match n.kind() {
            "class_declaration" => self.visit_class(n, ctx),
            "method_invocation" => self.visit_call(n, ctx),
            "dml_expression" => self.visit_dml(n, ctx),
            "assignment_expression" if is_assignment(n) => {
                if let Some(q) = first_soql(n) {
                    self.check_access(q, ctx);
                }
            }
            "variable_declarator"
                if n.parent().is_some_and(|p| {
                    matches!(p.kind(), "local_variable_declaration" | "field_declaration")
                }) =>
            {
                let decl = n.parent().unwrap();
                if let (Some(t), Some(name)) = (
                    decl.child_by_field_name("type"),
                    n.child_by_field_name("name"),
                ) {
                    let ty = simple_type(&type_text(t, ctx));
                    self.vars.insert((dt(n), ctx.text(name).to_string()), ty);
                }
                if let Some(q) = first_soql(n) {
                    self.check_access(q, ctx);
                }
            }
            // A property: its type is mapped, its accessors never visited.
            "field_declaration" if named(n).iter().any(|c| c.kind() == "accessor_list") => {
                if let Some(t) = n.child_by_field_name("type") {
                    let ty = simple_type(&type_text(t, ctx));
                    for d in named(n)
                        .into_iter()
                        .filter(|c| c.kind() == "variable_declarator")
                    {
                        if let Some(name) = d.child_by_field_name("name") {
                            self.vars
                                .insert((dt(n), ctx.text(name).to_string()), ty.clone());
                        }
                    }
                }
            }
            "formal_parameter" => {
                // PMD does not map catch parameters.
                if n.parent().is_some_and(|p| p.kind() != "catch_clause") {
                    self.map_var(n, ctx);
                }
            }
            "return_statement" => {
                if let Some(q) = first_soql(n) {
                    self.check_access(q, ctx);
                }
            }
            "enhanced_for_statement" => {
                let value = n.child_by_field_name("value");
                if let Some(q) = value.filter(|v| is_soql(*v)) {
                    self.check_access(q, ctx);
                }
                self.map_var(n, ctx);
                for c in [value, n.child_by_field_name("body")].into_iter().flatten() {
                    self.visit(c, ctx);
                }
            }
            _ => self.visit_children(n, ctx),
        }
    }

    fn visit_children(&mut self, n: Node<'t>, ctx: &mut Ctx) {
        let mut c = n.walk();
        let kids: Vec<_> = n.named_children(&mut c).collect();
        for k in kids {
            self.visit(k, ctx);
        }
    }

    /// Maps a parameter or for-each variable (`type` and `name` fields).
    fn map_var(&mut self, n: Node, ctx: &Ctx) {
        if let (Some(t), Some(name)) =
            (n.child_by_field_name("type"), n.child_by_field_name("name"))
        {
            let ty = simple_type(&type_text(t, ctx));
            self.vars.insert((dt(n), ctx.text(name).to_string()), ty);
        }
    }

    fn visit_class(&mut self, class: Node<'t>, ctx: &mut Ctx) {
        if is_test_class(class, ctx) || is_system_level(class, ctx) {
            return;
        }
        self.register_methods(class, ctx);
        let Some(body) = class.child_by_field_name("body") else {
            return;
        };
        // PMD's tree lists fields first, then properties, then the rest.
        let members = named(body);
        let is_prop = |m: &Node| named(*m).iter().any(|c| c.kind() == "accessor_list");
        let fields = members
            .iter()
            .filter(|m| m.kind() == "field_declaration" && !is_prop(m));
        let props = members
            .iter()
            .filter(|m| m.kind() == "field_declaration" && is_prop(m));
        let rest = members.iter().filter(|m| m.kind() != "field_declaration");
        let order: Vec<Node<'t>> = fields.chain(props).chain(rest).copied().collect();
        for m in order {
            self.visit(m, ctx);
        }
    }

    /// Registers the methods, constructors and static blocks below `root`;
    /// for a script (`parser_output`) only its own, not those of its types.
    fn register_methods(&mut self, root: Node<'t>, ctx: &Ctx) {
        let skip_types = root.kind() == "parser_output";
        for_each_descendant(root, skip_types, |m| {
            let (name, arity) = match m.kind() {
                "method_declaration" => (
                    name_of(m, ctx).unwrap_or("").to_string(),
                    m.child_by_field_name("parameters").map_or(0, |p| {
                        named(p)
                            .iter()
                            .filter(|x| x.kind() == "formal_parameter")
                            .count()
                    }),
                ),
                "constructor_declaration" => (
                    "<init>".to_string(),
                    m.child_by_field_name("parameters").map_or(0, |p| {
                        named(p)
                            .iter()
                            .filter(|x| x.kind() == "formal_parameter")
                            .count()
                    }),
                ),
                "static_initializer" => ("<clinit>".to_string(), 0),
                _ => return,
            };
            self.methods.insert((dt(m), name, arity), m);
        });
    }

    fn visit_call(&mut self, call: Node<'t>, ctx: &mut Ctx) {
        let is_database = call
            .child_by_field_name("object")
            .is_some_and(|o| o.kind() == "identifier" && eq_ci(ctx.text(o), "Database"));
        if !is_database {
            self.collect(call, ctx);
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
        let Some(kind) = named(dml).into_iter().find(|c| c.kind() == "dml_type") else {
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
            .filter(|c| !matches!(c.kind(), "dml_type" | "dml_security_mode"))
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
    fn collect(&mut self, call: Node, ctx: &Ctx) {
        let method = call_name(call, ctx);
        let names = receiver(call, ctx);
        if !names.is_empty() {
            // `Schema.sObjectType.Account.isCreateable()` (case-sensitive).
            if let Some(i) = names
                .windows(2)
                .rposition(|w| w[0] == "Schema" && w[1] == "sObjectType")
                && let Some(obj) = names.get(i + 2)
            {
                self.add_check((dt(call), obj.to_string()), method);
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
                    self.esapi.insert((dt(call), names[0].to_string()), op);
                }
            }
        }
        let Some(nested) = call
            .child_by_field_name("object")
            .filter(|o| o.kind() == "method_invocation")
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
            self.add_check((dt(nested), nested_names[0].to_string()), method);
        } else if let Some(get) = nested.child_by_field_name("object").filter(|o| {
            o.kind() == "method_invocation" && eq_ci(call_name(*o, ctx), "getSObjectType")
        }) {
            // `Account.getSObjectType().getDescribe().isCreateable()`
            if let Some(obj) = receiver(get, ctx).first() {
                self.add_check((dt(get), obj.to_string()), method);
            }
        }
    }

    /// `ESAPI.accessController().<method>(...)`.
    fn is_esapi(&self, call: Node, ctx: &Ctx) -> bool {
        call.child_by_field_name("object")
            .filter(|o| {
                o.kind() == "method_invocation" && eq_ci(call_name(*o, ctx), "accessController")
            })
            .and_then(|ac| ac.child_by_field_name("object"))
            .is_some_and(|o| o.kind() == "identifier" && eq_ci(ctx.text(o), "ESAPI"))
    }

    /// PMD's `checkForCRUD` for a DML statement or `Database` call.
    fn check_crud(&mut self, node: Node<'t>, operands: &[Node<'t>], op: &str, ctx: &mut Ctx) {
        for c in self.prev_calls(node, ctx) {
            self.collect(c, ctx);
        }
        if in_test(node, ctx) {
            return;
        }
        self.check_inline(node, operands, op, ctx);
        if let Some(v) = operands.iter().find(|o| var_expr(**o, ctx).is_some())
            && let Some(ty) = fq_var(*v, ctx).and_then(|k| self.vars.get(&k))
        {
            let key = (dt(node), ty.clone());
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
                let key = (dt(*o), type_text(t, ctx));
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
    fn check_access(&mut self, q: Node<'t>, ctx: &mut Ctx) {
        let qdt = dt(q);
        let types: Vec<Key> = from_types(query_text(q, ctx))
            .into_iter()
            .map(|t| (qdt, t.to_string()))
            .collect();
        for c in self.prev_calls(q, ctx) {
            self.collect(c, ctx);
        }
        if in_test(q, ctx) {
            return;
        }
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
        let local_decl = |n: Node<'t>| {
            ancestors(n).find(|a| {
                a.kind() == "variable_declarator"
                    && a.parent()
                        .is_some_and(|p| p.kind() == "local_variable_declaration")
            })
        };
        let decl_key = |d: Node, ctx: &Ctx| {
            let ty = d
                .parent()
                .and_then(|p| p.child_by_field_name("type"))
                .map_or(String::new(), |t| simple_type(&type_text(t, ctx)));
            (dt(d), ty)
        };
        if let Some(d) = local_decl(q)
            && run(self, decl_key(d, ctx), ctx)
        {
            return;
        }
        if let Some(a) = ancestors(q).find(|a| is_assignment(*a)) {
            let var = ["left", "right"]
                .iter()
                .filter_map(|f| a.child_by_field_name(f))
                .find(|v| var_expr(*v, ctx).is_some());
            if let Some(ty) = var
                .and_then(|v| fq_var(v, ctx))
                .and_then(|k| self.vars.get(&k))
                && run(self, (NO_TYPE, ty.clone()), ctx)
            {
                return;
            }
        }
        if ancestors(q).any(|a| a.kind() == "return_statement") {
            let ret = enclosing(q, METHOD_KINDS)
                .and_then(|m| {
                    m.child_by_field_name("type")
                        .map(|t| (dt(m), type_text(t, ctx)))
                })
                .unwrap_or((NO_TYPE, String::new()));
            if run(self, ret, ctx) {
                return;
            }
        }
        if let Some(f) = enclosing(q, &["enhanced_for_statement"]) {
            let reported = if types.is_empty() {
                local_decl(f).is_some_and(|d| run(self, decl_key(d, ctx), ctx))
            } else {
                run(self, (NO_TYPE, String::new()), ctx)
            };
            if reported {
                return;
            }
        }
        if let Some(fd) = enclosing(q, &["field_declaration"]) {
            let ty = fd
                .child_by_field_name("type")
                .map_or(String::new(), |t| simple_type(&type_text(t, ctx)));
            run(self, (dt(fd), ty), ctx);
        }
    }

    /// PMD's `getPreviousMethodCalls`: calls in local methods invoked before
    /// `node` in its method, plus every call in constructors and static blocks,
    /// resolved one more level.
    fn prev_calls(&self, node: Node<'t>, ctx: &Ctx) -> Vec<Node<'t>> {
        let mut calls = Calls::default();
        let Some(outer) = enclosing(node, METHOD_KINDS) else {
            return Vec::new();
        };
        if let Some(body) = method_body(outer) {
            self.eval_block(node, body, &mut calls, ctx);
        }
        for m in self.methods.values() {
            if matches!(m.kind(), "constructor_declaration" | "static_initializer") {
                calls.extend_calls(*m);
            }
        }
        for c in calls.list.clone() {
            if c != node
                && let Some(m) = self.resolve(c, ctx)
            {
                calls.extend_calls(m);
            }
        }
        calls.list
    }

    fn eval_block(&self, node: Node<'t>, block: Node<'t>, calls: &mut Calls<'t>, ctx: &Ctx) {
        for n in named(block) {
            if n.kind() == "if_statement" {
                let mut blocks = Vec::new();
                for_each_descendant(n, false, |b| {
                    if b.kind() == "block" {
                        blocks.push(b);
                    }
                });
                for b in blocks {
                    self.eval_block(node, b, calls, ctx);
                }
            }
            // In PMD's tree a DML statement is the statement itself, so it is
            // not among its own descendants.
            let stmt = match n.named_child(0) {
                Some(e) if n.kind() == "expression_statement" && e.kind() == "dml_expression" => e,
                _ => n,
            };
            if first_desc(stmt, |d| same_class(d, node, ctx)) == Some(node) {
                break;
            }
            if let Some(c) = first_desc(stmt, |d| d.kind() == "method_invocation")
                && c != node
                && let Some(m) = self.resolve(c, ctx)
            {
                calls.extend_calls(m);
            }
        }
    }

    /// The local method a call names: `T:name:argCount`, receiver ignored.
    fn resolve(&self, call: Node, ctx: &Ctx) -> Option<Node<'t>> {
        let key = (dt(call), call_name(call, ctx).to_string(), args(call).len());
        self.methods.get(&key).copied()
    }
}

/// True if `d` is the same PMD node class as `node`.
fn same_class(d: Node, node: Node, ctx: &Ctx) -> bool {
    match node.kind() {
        "dml_expression" => {
            d.kind() == "dml_expression" && {
                let ty = |n: Node| {
                    named(n)
                        .into_iter()
                        .find(|c| c.kind() == "dml_type")
                        .map(|t| ctx.text(t).to_ascii_lowercase())
                };
                ty(d) == ty(node)
            }
        }
        "query_expression" => is_soql(d),
        k => d.kind() == k,
    }
}

/// Insertion-ordered set of calls.
#[derive(Default)]
struct Calls<'t> {
    list: Vec<Node<'t>>,
    seen: HashSet<usize>,
}

impl<'t> Calls<'t> {
    /// Adds every call inside `m`.
    fn extend_calls(&mut self, m: Node<'t>) {
        for_each_descendant(m, false, |c| {
            if c.kind() == "method_invocation" && self.seen.insert(c.id()) {
                self.list.push(c);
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
