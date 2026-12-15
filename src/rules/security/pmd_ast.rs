//! PMD's Apex AST, seen through tree-sitter, for the security rules that
//! port PMD's taint checks (ApexOpenRedirect, ApexXSSFromURLParam,
//! ApexXSSFromEscapeFalse). PMD drops parentheses, keeps a method call's
//! receiver apart from its arguments, and names variables by their defining
//! type plus `obj.name` or `name` (`Helper.getFQVariableName`).

use crate::rules::prelude::*;

/// A variable as PMD names it: defining type (class node id), then the
/// object (one name, or empty) and the name. Case-sensitive, like PMD.
pub type Key<'a> = (usize, &'a str, &'a str);

pub fn unparen(mut n: Node) -> Node {
    while n.kind() == "parenthesized_expression" {
        match n.named_child(0) {
            Some(c) => n = c,
            None => break,
        }
    }
    n
}

/// PMD's `VariableExpression`: a name, or a field read other than
/// `Trigger.<x>` (a trigger variable in PMD's AST).
pub fn is_var(n: Node, ctx: &Ctx) -> bool {
    match n.kind() {
        "identifier" => true,
        "field_access" => !n
            .child_by_field_name("object")
            .is_some_and(|o| o.kind() == "identifier" && eq_ci(ctx.text(o), "Trigger")),
        _ => false,
    }
}

/// `Helper.getFQVariableName` of a variable expression in class `class`.
pub fn key<'a>(class: usize, n: Node, ctx: &Ctx<'a, '_>) -> Option<Key<'a>> {
    match n.kind() {
        "identifier" => Some((class, "", ctx.text(n))),
        "field_access" => {
            let field = ctx.text(n.child_by_field_name("field")?);
            // Only a one-name object is part of the name.
            let obj = n
                .child_by_field_name("object")
                .filter(|o| o.kind() == "identifier")
                .map_or("", |o| ctx.text(o));
            Some((class, obj, field))
        }
        _ => None,
    }
}

pub fn is_literal(n: Node) -> bool {
    matches!(
        n.kind(),
        "string_literal" | "int" | "decimal_floating_point_literal" | "boolean" | "null_literal"
    )
}

/// PMD's `BinaryExpression`: arithmetic and bitwise operators, not comparisons
/// or `&&`/`||` (those are `BooleanExpression`).
pub fn is_binary(n: Node, ctx: &Ctx) -> bool {
    n.kind() == "binary_expression"
        && matches!(
            binary_op(n, ctx),
            Some("+" | "-" | "*" | "/" | "%" | "<<" | ">>" | ">>>" | "&" | "|" | "^")
        )
}

pub fn is_call(n: Node) -> bool {
    n.kind() == "method_invocation"
}

/// A node's children in PMD's AST, for the nodes these rules look into:
/// a call's or `new`'s arguments (not the receiver), a binary expression's
/// operands, an assignment's sides, a declarator's value then its name, a
/// `return`'s value. Parentheses are dropped.
pub fn children(n: Node) -> Vec<Node> {
    let out: Vec<Node> = match n.kind() {
        "method_invocation" | "object_creation_expression" => args(n),
        "binary_expression" => ["left", "right"]
            .iter()
            .filter_map(|f| n.child_by_field_name(f))
            .collect(),
        "assignment_expression" => ["left", "right"]
            .iter()
            .filter_map(|f| n.child_by_field_name(f))
            .collect(),
        "variable_declarator" => ["value", "name"]
            .iter()
            .filter_map(|f| n.child_by_field_name(f))
            .collect(),
        "return_statement" => n.named_child(0).into_iter().collect(),
        _ => Vec::new(),
    };
    out.into_iter().map(unparen).collect()
}

/// `Helper.isMethodCallChain`: `call` is `names[0].names[1]()...names[n]()`,
/// with a one-name receiver at the start.
pub fn is_chain(call: Node, names: &[&str], ctx: &Ctx) -> bool {
    let Some((last, rest)) = names.split_last() else {
        return false;
    };
    if !is_call(call)
        || !call
            .child_by_field_name("name")
            .is_some_and(|m| eq_ci(ctx.text(m), last))
    {
        return false;
    }
    match call.child_by_field_name("object").map(unparen) {
        Some(r) if is_call(r) => is_chain(r, rest, ctx),
        Some(r) => rest.len() == 1 && r.kind() == "identifier" && eq_ci(ctx.text(r), rest[0]),
        None => false,
    }
}

/// `Helper.isTestMethodOrClass` and `Helper.isSystemLevelClass` for a class.
pub fn skipped_class(class: Node, ctx: &Ctx) -> bool {
    is_test_method(class, ctx) || is_system_level(class, ctx)
}
