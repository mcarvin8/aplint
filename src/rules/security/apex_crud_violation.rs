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

const SKIP_KINDS: &[&str] = &[
    "modifiers",
    "generic_type",
    "array_type",
    "scoped_type_identifier",
    "type_arguments",
    "string_literal",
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
        if !may_access_data(ctx.src) {
            return;
        }
        let mut st = State {
            ix: Index { stack: Vec::new() },
            cursors: Vec::new(),
            vars: HashMap::new(),
            checks: HashMap::new(),
            esapi: HashMap::new(),
            methods: HashMap::new(),
            ctors: HashMap::new(),
        };
        // An anonymous script: its own methods resolve like a class's.
        st.ix.push(node);
        st.register_methods(node, ctx);
        st.ix.pop();
        st.visit_children(node, ctx);
    }
}

struct State<'t> {
    ix: Index<'t>,
    /// `T:var` -> simple type name.
    vars: HashMap<Key, String>,
    /// `T:Object` -> method names called on its describe result.
    checks: HashMap<Key, Vec<String>>,
    /// `T:Object` -> operation authorized through ESAPI.
    esapi: HashMap<Key, &'static str>,
    /// `T:name:arity` -> method, constructor (`<init>`) or static block (`<clinit>`).
    methods: HashMap<(usize, String, usize), (Node<'t>, usize)>,
    /// The constructors and static blocks among `methods`.
    ctors: HashMap<(usize, String, usize), (Node<'t>, usize)>,
    /// Spare cursors: `Node::walk` allocates.
    cursors: Vec<TreeCursor<'t>>,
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

/// Ancestry for the nodes the rule asks about. tree-sitter's `Node::parent`
/// searches down from the root, which is slow under a wide class body, so
/// ancestors come from the visitor's path (`stack`, with each node's
/// defining type) plus a short descent from the nearest node on it.
struct Index<'t> {
    stack: Vec<(Node<'t>, usize)>,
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

impl<'t> Index<'t> {
    fn push(&mut self, n: Node<'t>) {
        let outer = self.stack.last().map_or(0, |s| s.1);
        let dt = if TYPE_KINDS.contains(&n.k()) {
            n.id()
        } else {
            outer
        };
        self.stack.push((n, dt));
    }

    fn pop(&mut self) {
        self.stack.pop();
    }

    /// Walks from the deepest path node containing `n` down to `n`, calling
    /// `f` on each node passed (not `n`). Returns that node's stack index and
    /// `n`'s defining type.
    fn descend(&self, n: Node<'t>, mut f: impl FnMut(Node<'t>)) -> (usize, usize) {
        'anchor: for i in (0..self.stack.len()).rev() {
            let (s, sdt) = self.stack[i];
            if s.id() == n.id() {
                return (i, sdt);
            }
            if s.start_byte() > n.start_byte() || n.end_byte() > s.end_byte() {
                continue;
            }
            let mut down = Vec::new();
            let mut cur = s;
            while cur.id() != n.id() {
                match cur.child_with_descendant(n) {
                    Some(c) if c.id() != cur.id() => {
                        down.push(cur);
                        cur = c;
                    }
                    _ => continue 'anchor,
                }
            }
            let mut dt = sdt;
            for (k, d) in down.iter().enumerate() {
                if k > 0 && TYPE_KINDS.contains(&d.k()) {
                    dt = d.id();
                }
                f(*d);
            }
            if TYPE_KINDS.contains(&n.k()) {
                dt = n.id();
            }
            return (i, dt);
        }
        (0, 0)
    }

    /// Ancestors of `n`, nearest first.
    fn ancestors(&self, n: Node<'t>) -> std::vec::IntoIter<Node<'t>> {
        let mut down = Vec::new();
        let (i, _) = self.descend(n, |d| down.push(d));
        // `down` starts at the anchor, `stack[i]`.
        let mut up: Vec<Node<'t>> = down.into_iter().rev().collect();
        up.extend(self.stack[..i].iter().rev().map(|s| s.0));
        up.into_iter()
    }

    fn parent(&self, n: Node<'t>) -> Option<Node<'t>> {
        self.ancestors(n).next()
    }

    fn enclosing(&self, n: Node<'t>, kinds: &[&str]) -> Option<Node<'t>> {
        self.ancestors(n).find(|a| kinds.contains(&a.k()))
    }

    /// Id of the type declaration that contains `n` (or `n` itself).
    fn dt(&self, n: Node<'t>) -> usize {
        self.descend(n, |_| {}).1
    }

    /// `Name = 'x'` inside `new Account(...)` is a name/value pair, not an assignment.
    fn is_assignment(&self, n: Node<'t>) -> bool {
        if n.k() != "assignment_expression" {
            return false;
        }
        let mut up = self.ancestors(n);
        !(up.next().is_some_and(|p| p.k() == "argument_list")
            && up
                .next()
                .is_some_and(|g| g.k() == "object_creation_expression"))
    }

    /// PMD's `getFQVariableName` for a variable expression.
    fn fq_var(&self, n: Node<'t>, ctx: &Ctx) -> Option<Key> {
        let (names, image) = var_expr(n, ctx)?;
        let name = if names.len() == 1 {
            format!("{}.{image}", names[0])
        } else {
            image.to_string()
        };
        Some((self.dt(n), name))
    }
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
    n.k() == "query_expression" && n.named_child(0).is_some_and(|b| b.k() == "soql_query_body")
}

fn first_soql(n: Node) -> Option<Node> {
    first_desc(n, is_soql)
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
fn receiver<'a>(call: Node, ctx: &Ctx<'a>) -> Vec<&'a str> {
    call.child_by_field_name("object")
        .and_then(|o| chain(o, ctx))
        .unwrap_or_default()
}

/// A `VariableExpression`: `(qualifier names, name)`.
fn var_expr<'a>(n: Node, ctx: &Ctx<'a>) -> Option<(Vec<&'a str>, &'a str)> {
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

fn call_name<'a>(call: Node, ctx: &Ctx<'a>) -> &'a str {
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

fn method_body(m: Node) -> Option<Node> {
    m.child_by_field_name("body")
        .or_else(|| named(m).into_iter().find(|c| c.k() == "block"))
}

impl<'t> State<'t> {
    /// The method on the visit path, with its defining type. DML and queries
    /// are checked from the visit, so this is their enclosing method.
    fn path_method(&self) -> Option<(Node<'t>, usize)> {
        self.ix
            .stack
            .iter()
            .rev()
            .find(|s| METHOD_KINDS.contains(&s.0.k()))
            .copied()
    }

    /// PMD skips checks in test classes and methods. Test classes are never
    /// visited, so only the enclosing method can be one.
    fn in_test_method(&self, ctx: &Ctx) -> bool {
        self.path_method()
            .is_some_and(|(m, _)| is_test_method(m, ctx))
    }

    /// Parent of the node being visited: the top of the visit path.
    fn on_path_parent(&self) -> Option<Node<'t>> {
        self.ix.stack.last().map(|s| s.0)
    }

    /// Defining type of the (non-type) node being visited.
    fn on_path_dt(&self) -> usize {
        self.ix.stack.last().map_or(0, |s| s.1)
    }

    /// `Index::is_assignment` for the node being visited.
    fn on_path_assignment(&self) -> bool {
        let s = &self.ix.stack;
        !(s.len() >= 2
            && s[s.len() - 1].0.k() == "argument_list"
            && s[s.len() - 2].0.k() == "object_creation_expression")
    }

    fn visit(&mut self, n: Node<'t>, ctx: &mut Ctx) {
        match n.k() {
            "class_declaration" => self.visit_class(n, ctx),
            "method_invocation" => self.visit_call(n, ctx),
            "dml_expression" => self.visit_dml(n, ctx),
            "assignment_expression" if self.on_path_assignment() => {
                if let Some(q) = first_soql(n) {
                    self.check_access(q, ctx);
                }
            }
            "variable_declarator"
                if self.on_path_parent().is_some_and(|p| {
                    matches!(p.k(), "local_variable_declaration" | "field_declaration")
                }) =>
            {
                let decl = self.on_path_parent().unwrap();
                if let (Some(t), Some(name)) = (
                    decl.child_by_field_name("type"),
                    n.child_by_field_name("name"),
                ) {
                    let ty = simple_type(&type_text(t, ctx));
                    self.vars
                        .insert((self.on_path_dt(), ctx.text(name).to_string()), ty);
                }
                if let Some(q) = first_soql(n) {
                    self.check_access(q, ctx);
                }
            }
            // A property: its type is mapped, its accessors never visited.
            "field_declaration" if named(n).iter().any(|c| c.k() == "accessor_list") => {
                if let Some(t) = n.child_by_field_name("type") {
                    let ty = simple_type(&type_text(t, ctx));
                    for d in named(n)
                        .into_iter()
                        .filter(|c| c.k() == "variable_declarator")
                    {
                        if let Some(name) = d.child_by_field_name("name") {
                            self.vars.insert(
                                (self.on_path_dt(), ctx.text(name).to_string()),
                                ty.clone(),
                            );
                        }
                    }
                }
            }
            "formal_parameter" => {
                // PMD does not map catch parameters.
                if self
                    .on_path_parent()
                    .is_some_and(|p| p.k() != "catch_clause")
                {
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
                self.ix.push(n);
                for c in [value, n.child_by_field_name("body")].into_iter().flatten() {
                    self.visit(c, ctx);
                }
                self.ix.pop();
            }
            _ => self.visit_children(n, ctx),
        }
    }

    fn visit_children(&mut self, n: Node<'t>, ctx: &mut Ctx) {
        if n.child_count() == 0 {
            return;
        }
        let mut c = self.cursors.pop().unwrap_or_else(|| n.walk());
        self.ix.push(n);
        for k in n.named_children(&mut c) {
            // Leaves, types, modifiers and string literals hold nothing the
            // rule visits.
            if k.child_count() > 0 && !SKIP_KINDS.contains(&k.k()) {
                self.visit(k, ctx);
            }
        }
        self.ix.pop();
        self.cursors.push(c);
    }

    /// Maps a parameter or for-each variable (`type` and `name` fields).
    fn map_var(&mut self, n: Node, ctx: &Ctx) {
        if let (Some(t), Some(name)) =
            (n.child_by_field_name("type"), n.child_by_field_name("name"))
        {
            let ty = simple_type(&type_text(t, ctx));
            self.vars
                .insert((self.on_path_dt(), ctx.text(name).to_string()), ty);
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
        let is_prop = |m: &Node| named(*m).iter().any(|c| c.k() == "accessor_list");
        let fields = members
            .iter()
            .filter(|m| m.k() == "field_declaration" && !is_prop(m));
        let props = members
            .iter()
            .filter(|m| m.k() == "field_declaration" && is_prop(m));
        let rest = members.iter().filter(|m| m.k() != "field_declaration");
        let order: Vec<Node<'t>> = fields.chain(props).chain(rest).copied().collect();
        self.ix.push(class);
        self.ix.push(body);
        for m in order {
            self.visit(m, ctx);
        }
        self.ix.pop();
        self.ix.pop();
    }

    /// Registers the methods, constructors and static blocks below `root`;
    /// for a script (`parser_output`) only its own, not those of its types.
    fn register_methods(&mut self, root: Node<'t>, ctx: &Ctx) {
        let skip_types = root.k() == "parser_output";
        let dt = self.ix.dt(root);
        self.register_in(root, dt, skip_types, ctx);
    }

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
                if m.k() != "method_declaration" {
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

    fn visit_call(&mut self, call: Node<'t>, ctx: &mut Ctx) {
        let is_database = call
            .child_by_field_name("object")
            .is_some_and(|o| o.k() == "identifier" && eq_ci(ctx.text(o), "Database"));
        if !is_database {
            let dt = self.ix.stack.last().map_or(0, |s| s.1);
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
            && let Some(ty) = self.ix.fq_var(*v, ctx).and_then(|k| self.vars.get(&k))
        {
            let key = (self.ix.dt(node), ty.clone());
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
                let key = (self.ix.dt(*o), type_text(t, ctx));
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
        let qdt = self.ix.dt(q);
        let types: Vec<Key> = from_types(query_text(q, ctx))
            .into_iter()
            .map(|t| (qdt, t.to_string()))
            .collect();
        for (c, dt) in self.prev_calls(q, ctx) {
            self.collect(c, dt, ctx);
        }
        if self.in_test_method(ctx) {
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
            self.ix.ancestors(n).find(|a| {
                a.k() == "variable_declarator"
                    && self
                        .ix
                        .parent(*a)
                        .is_some_and(|p| p.k() == "local_variable_declaration")
            })
        };
        let decl_key = |d: Node<'t>, ctx: &Ctx| {
            let ty = self
                .ix
                .parent(d)
                .and_then(|p| p.child_by_field_name("type"))
                .map_or(String::new(), |t| simple_type(&type_text(t, ctx)));
            (self.ix.dt(d), ty)
        };
        if let Some(d) = local_decl(q)
            && run(self, decl_key(d, ctx), ctx)
        {
            return;
        }
        if let Some(a) = self.ix.ancestors(q).find(|a| self.ix.is_assignment(*a)) {
            let var = ["left", "right"]
                .iter()
                .filter_map(|f| a.child_by_field_name(f))
                .find(|v| var_expr(*v, ctx).is_some());
            if let Some(ty) = var
                .and_then(|v| self.ix.fq_var(v, ctx))
                .and_then(|k| self.vars.get(&k))
                && run(self, (NO_TYPE, ty.clone()), ctx)
            {
                return;
            }
        }
        if self.ix.ancestors(q).any(|a| a.k() == "return_statement") {
            let ret = self
                .ix
                .enclosing(q, METHOD_KINDS)
                .and_then(|m| {
                    m.child_by_field_name("type")
                        .map(|t| (self.ix.dt(m), type_text(t, ctx)))
                })
                .unwrap_or((NO_TYPE, String::new()));
            if run(self, ret, ctx) {
                return;
            }
        }
        if let Some(f) = self.ix.enclosing(q, &["enhanced_for_statement"]) {
            let reported = if types.is_empty() {
                local_decl(f).is_some_and(|d| run(self, decl_key(d, ctx), ctx))
            } else {
                run(self, (NO_TYPE, String::new()), ctx)
            };
            if reported {
                return;
            }
        }
        if let Some(fd) = self.ix.enclosing(q, &["field_declaration"]) {
            let ty = fd
                .child_by_field_name("type")
                .map_or(String::new(), |t| simple_type(&type_text(t, ctx)));
            run(self, (self.ix.dt(fd), ty), ctx);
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
            self.eval_block(node, body, dt, &mut calls, ctx);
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
                    self.eval_block(node, b, dt, calls, ctx);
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
            if holds_node && first_desc(stmt, |d| same_class(d, node, ctx)) == Some(node) {
                break;
            }
            if let Some(c) = first_desc(stmt, |d| d.k() == "method_invocation")
                && c != node
                && let Some((m, mdt)) = self.resolve(c, dt, ctx)
            {
                calls.extend_calls(m, mdt);
            }
        }
    }

    /// The local method a call names: `T:name:argCount`, receiver ignored.
    fn resolve(&self, call: Node, dt: usize, ctx: &Ctx) -> Option<(Node<'t>, usize)> {
        let arity = call.child_by_field_name("arguments").map_or(0, |l| {
            let mut c = l.walk();
            l.named_children(&mut c).filter(|a| !is_comment(*a)).count()
        });
        let key = (dt, call_name(call, ctx).to_string(), arity);
        self.methods.get(&key).copied()
    }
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
