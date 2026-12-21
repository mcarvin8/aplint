//! AST helpers shared by rules. Apex is case-insensitive, so every name
//! comparison here ignores ASCII case.

use super::Ctx;
use tree_sitter::Node;

/// Declarations that start a new type scope.
pub const TYPE_DECLS: &[&str] = &[
    "class_declaration",
    "interface_declaration",
    "enum_declaration",
    "trigger_declaration",
];

/// Loop statements.
pub const LOOPS: &[&str] = &[
    "for_statement",
    "enhanced_for_statement",
    "while_statement",
    "do_statement",
];

/// `Database.*` methods that perform DML.
pub const DATABASE_DML: &[&str] = &[
    "insert",
    "insertasync",
    "insertimmediate",
    "update",
    "updateasync",
    "updateimmediate",
    "upsert",
    "delete",
    "deleteasync",
    "deleteimmediate",
    "undelete",
    "merge",
    "convertlead",
    "emptyrecyclebin",
];

/// Case-insensitive equality.
pub fn eq_ci(a: &str, b: &str) -> bool {
    a.eq_ignore_ascii_case(b)
}

/// Case-insensitive equality that also ignores whitespace in `a`
/// (so `System . Assert` matches `System.Assert`).
pub fn eq_ci_ws(a: &str, b: &str) -> bool {
    let mut a = a.chars().filter(|c| !c.is_whitespace());
    let mut b = b.chars();
    loop {
        match (a.next(), b.next()) {
            (None, None) => return true,
            (Some(x), Some(y)) if x.eq_ignore_ascii_case(&y) => {}
            _ => return false,
        }
    }
}

pub fn is_comment(n: Node) -> bool {
    matches!(n.kind(), "line_comment" | "block_comment")
}

/// A `{ }` block with no statements (comments don't count, as in PMD).
pub fn is_empty_block(n: Node) -> bool {
    if n.kind() != "block" {
        return false;
    }
    let mut c = n.walk();
    n.named_children(&mut c).all(is_comment)
}

/// Ancestors of `n`, nearest first (excluding `n`).
pub fn ancestors<'t>(n: Node<'t>) -> impl Iterator<Item = Node<'t>> {
    std::iter::successors(n.parent(), |p| p.parent())
}

/// Nearest ancestor whose kind is in `kinds`.
pub fn enclosing<'t>(n: Node<'t>, kinds: &[&str]) -> Option<Node<'t>> {
    ancestors(n).find(|a| kinds.contains(&a.kind()))
}

/// Nearest enclosing method, constructor, initializer or trigger body.
pub fn enclosing_member(n: Node) -> Option<Node> {
    enclosing(
        n,
        &[
            "method_declaration",
            "constructor_declaration",
            "static_initializer",
            "trigger_declaration",
        ],
    )
}

/// The outermost class that contains `n` (or `n` itself if it is one).
pub fn top_level_class(n: Node) -> Option<Node> {
    std::iter::once(n)
        .chain(ancestors(n))
        .filter(|a| a.kind() == "class_declaration")
        .last()
}

/// Calls `f` on every node below `root` (pre-order, `root` excluded) until it
/// returns `true`. With `skip_types`, does not descend into nested class,
/// interface or enum declarations. Returns whether `f` ever returned `true`.
pub fn any_descendant<'t>(
    root: Node<'t>,
    skip_types: bool,
    mut f: impl FnMut(Node<'t>) -> bool,
) -> bool {
    let mut cursor = root.walk();
    if !cursor.goto_first_child() {
        return false;
    }
    loop {
        let n = cursor.node();
        if f(n) {
            return true;
        }
        let descend = !(skip_types && TYPE_DECLS.contains(&n.kind()));
        if descend && cursor.goto_first_child() {
            continue;
        }
        loop {
            if cursor.goto_next_sibling() {
                break;
            }
            if !cursor.goto_parent() {
                return false;
            }
        }
    }
}

/// Calls `f` on every node below `root`; see [`any_descendant`].
pub fn for_each_descendant<'t>(root: Node<'t>, skip_types: bool, mut f: impl FnMut(Node<'t>)) {
    any_descendant(root, skip_types, |n| {
        f(n);
        false
    });
}

/// The `modifiers` child of a declaration.
pub fn modifiers(decl: Node) -> Option<Node> {
    let mut c = decl.walk();
    decl.named_children(&mut c)
        .find(|n| n.kind() == "modifiers")
}

/// The annotation named `name` on a declaration.
pub fn annotation<'t>(decl: Node<'t>, name: &str, ctx: &Ctx) -> Option<Node<'t>> {
    let mods = modifiers(decl)?;
    let mut c = mods.walk();
    mods.named_children(&mut c).find(|m| {
        m.kind() == "annotation"
            && m.child_by_field_name("name")
                .is_some_and(|n| eq_ci(ctx.text(n), name))
    })
}

/// True if the declaration has the keyword modifier `kw` (e.g. `global`,
/// `testMethod`, `with sharing`; whitespace inside the modifier is ignored).
pub fn has_modifier(decl: Node, kw: &str, ctx: &Ctx) -> bool {
    let Some(mods) = modifiers(decl) else {
        return false;
    };
    let kw: String = kw.chars().filter(|c| !c.is_whitespace()).collect();
    let mut c = mods.walk();
    mods.named_children(&mut c)
        .any(|m| m.kind() == "modifier" && eq_ci_ws(ctx.text(m), &kw))
}

/// `@IsTest` class.
pub fn is_test_class(class: Node, ctx: &Ctx) -> bool {
    annotation(class, "isTest", ctx).is_some()
}

/// `@IsTest` or `testMethod` method.
pub fn is_test_method(method: Node, ctx: &Ctx) -> bool {
    annotation(method, "isTest", ctx).is_some() || has_modifier(method, "testMethod", ctx)
}

/// The `name` field's text.
pub fn name_of<'a>(n: Node, ctx: &Ctx<'a, '_>) -> Option<&'a str> {
    n.child_by_field_name("name").map(|x| ctx.text(x))
}

/// Arguments of a method invocation or object creation (comments skipped).
pub fn args<'t>(call: Node<'t>) -> Vec<Node<'t>> {
    let Some(list) = call.child_by_field_name("arguments") else {
        return Vec::new();
    };
    let mut c = list.walk();
    list.named_children(&mut c)
        .filter(|n| !is_comment(*n))
        .collect()
}

/// `(object, method name)` of a `method_invocation`; object is `None` for bare calls.
pub fn call<'a>(n: Node, ctx: &Ctx<'a, '_>) -> Option<(Option<&'a str>, &'a str)> {
    if n.kind() != "method_invocation" {
        return None;
    }
    let name = ctx.text(n.child_by_field_name("name")?);
    let obj = n.child_by_field_name("object").map(|o| ctx.text(o));
    Some((obj, name))
}

/// True if `n` is a call `obj.<one of names>(...)`.
pub fn is_call(n: Node, ctx: &Ctx, obj: &str, names: &[&str]) -> bool {
    matches!(call(n, ctx), Some((Some(o), m)) if eq_ci_ws(o, obj) && names.iter().any(|x| eq_ci(m, x)))
}

/// The operator token of a binary expression (`+`, `&&`, ...).
pub fn binary_op<'a>(n: Node, ctx: &Ctx<'a, '_>) -> Option<&'a str> {
    n.child_by_field_name("operator").map(|o| ctx.text(o))
}

/// DML statement (`insert x;`) or `Database.<dml>(...)` call.
pub fn is_dml(n: Node, ctx: &Ctx) -> bool {
    n.kind() == "dml_expression" || is_call(n, ctx, "Database", DATABASE_DML)
}

/// True if `root` contains DML, not counting nested type declarations.
pub fn contains_dml(root: Node, ctx: &Ctx) -> bool {
    any_descendant(root, true, |n| is_dml(n, ctx))
}

/// Inner text of a string literal (quotes removed).
pub fn string_value<'a>(n: Node, ctx: &Ctx<'a, '_>) -> Option<&'a str> {
    if n.kind() != "string_literal" {
        return None;
    }
    let t = ctx.text(n);
    Some(
        t.strip_prefix('\'')
            .unwrap_or(t)
            .strip_suffix('\'')
            .unwrap_or(t),
    )
}

/// Where a variable was declared.
pub struct VarDecl<'t> {
    /// Declared type node.
    pub ty: Node<'t>,
    /// Initializer, if any.
    pub value: Option<Node<'t>>,
    pub is_final: bool,
    /// True for method/constructor parameters.
    pub is_param: bool,
}

fn declarators<'t>(decl: Node<'t>) -> Vec<Node<'t>> {
    let mut c = decl.walk();
    decl.children_by_field_name("declarator", &mut c).collect()
}

fn var_from_decl<'t>(decl: Node<'t>, name: &str, ctx: &Ctx) -> Option<VarDecl<'t>> {
    let d = declarators(decl).into_iter().find(|d| {
        d.child_by_field_name("name")
            .is_some_and(|n| eq_ci(ctx.text(n), name))
    })?;
    Some(VarDecl {
        ty: decl.child_by_field_name("type")?,
        value: d.child_by_field_name("value"),
        is_final: has_modifier(decl, "final", ctx),
        is_param: false,
    })
}

/// Resolve `name` as seen from `at`: parameters and locals of the enclosing
/// method, then fields of the enclosing classes. Block scoping is ignored.
pub fn find_var<'t>(at: Node<'t>, name: &str, ctx: &Ctx) -> Option<VarDecl<'t>> {
    if let Some(member) = enclosing_member(at) {
        if let Some(params) = member.child_by_field_name("parameters") {
            let mut c = params.walk();
            for p in params.named_children(&mut c) {
                if p.kind() == "formal_parameter"
                    && p.child_by_field_name("name")
                        .is_some_and(|n| eq_ci(ctx.text(n), name))
                {
                    return Some(VarDecl {
                        ty: p.child_by_field_name("type")?,
                        value: None,
                        is_final: has_modifier(p, "final", ctx),
                        is_param: true,
                    });
                }
            }
        }
        let mut found = None;
        any_descendant(member, true, |n| {
            if n.kind() == "local_variable_declaration" {
                found = var_from_decl(n, name, ctx);
            }
            found.is_some()
        });
        if found.is_some() {
            return found;
        }
    }
    for class in ancestors(at).filter(|a| a.kind() == "class_declaration") {
        let Some(body) = class.child_by_field_name("body") else {
            continue;
        };
        let mut c = body.walk();
        for f in body.named_children(&mut c) {
            if f.kind() == "field_declaration" {
                if let Some(v) = var_from_decl(f, name, ctx) {
                    return Some(v);
                }
            }
        }
    }
    None
}

/// Value of a string expression when it is known statically: a literal, a
/// concatenation that starts with one, or a variable initialised with one.
pub fn literal_prefix<'a>(n: Node, ctx: &Ctx<'a, '_>, depth: u8) -> Option<&'a str> {
    match n.kind() {
        "string_literal" => string_value(n, ctx),
        "parenthesized_expression" => literal_prefix(n.named_child(0)?, ctx, depth),
        // Strings only concatenate with `+`.
        "binary_expression" => literal_prefix(n.child_by_field_name("left")?, ctx, depth),
        "identifier" if depth < 4 => {
            let v = find_var(n, ctx.text(n), ctx)?.value?;
            literal_prefix(v, ctx, depth + 1)
        }
        _ => None,
    }
}

/// Interfaces whose classes run in system context anyway. Like PMD, the name
/// must match as written: `System.Queueable` is not exempt.
const SYSTEM_LEVEL: &[&str] = &["Queueable", "Database.Batchable", "InstallHandler"];

/// True if `class` implements an interface PMD treats as system level.
pub fn is_system_level(class: Node, ctx: &Ctx) -> bool {
    let Some(list) = class
        .child_by_field_name("interfaces")
        .and_then(|i| i.named_child(0))
    else {
        return false;
    };
    let mut c = list.walk();
    list.named_children(&mut c).any(|t| {
        // `Database.Batchable<SObject>` is named without its type arguments.
        let t = if t.kind() == "generic_type" {
            t.named_child(0).unwrap_or(t)
        } else {
            t
        };
        SYSTEM_LEVEL.iter().any(|s| eq_ci_ws(ctx.text(t), s))
    })
}

/// `Node::kind` measures and validates the C string on every call; rules that
/// ask for kinds on every node read them from a table by kind id instead.
pub trait FastKind {
    fn k(&self) -> &'static str;
}

impl FastKind for Node<'_> {
    fn k(&self) -> &'static str {
        static NAMES: std::sync::OnceLock<Vec<String>> = std::sync::OnceLock::new();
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

/// The annotations Apex knows, spelled as PMD normalizes them.
pub const KNOWN_ANNOTATIONS: &[&str] = &[
    "AllowCertifiedApex",
    "AuraEnabled",
    "Deprecated",
    "Future",
    "HiddenFromDoc",
    "HttpDelete",
    "HttpGet",
    "HttpPatch",
    "HttpPost",
    "HttpPut",
    "InvocableMethod",
    "InvocableVariable",
    "IsTest",
    "JsonAccess",
    "NamespaceAccessible",
    "NamespaceGuard",
    "PermGuard",
    "PrivateApi",
    "ReadOnly",
    "RemoteAction",
    "RestResource",
    "SfdcOnly",
    "SuppressWarnings",
    "TestSetup",
    "TestVisible",
    "UseConnectDeserializer",
    "UseConnectSerializer",
    "VisibleApiVersion",
];

/// Canonical spelling of a known annotation that needs a case-only correction.
pub(crate) fn annotation_correction(raw: &str) -> Option<&'static str> {
    KNOWN_ANNOTATIONS
        .iter()
        .copied()
        .find(|a| eq_ci(a, raw) && *a != raw)
}
