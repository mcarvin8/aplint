//! Validate direct calls to default imports of Apex methods.
use oxc_ast::{
    AstKind,
    ast::{CallExpression, Expression, IdentifierReference, VariableDeclarationKind},
};
use oxc_semantic::Semantic;

fn declaration<'s, 'a>(
    id: &IdentifierReference<'_>,
    semantic: &'s Semantic<'a>,
) -> Option<&'s oxc_semantic::AstNode<'a>> {
    let symbol = semantic
        .scoping()
        .get_reference(id.reference_id.get()?)
        .symbol_id()?;
    Some(semantic.symbol_declaration(symbol))
}

fn invalid_value(value: &Expression<'_>) -> bool {
    value.is_literal()
        || matches!(
            value,
            Expression::ArrayExpression(_) | Expression::TemplateLiteral(_)
        )
}

pub(super) fn invalid_invocation(
    call: &CallExpression<'_>,
    semantic: &Semantic<'_>,
) -> Option<&'static str> {
    let Expression::Identifier(callee) = &call.callee else {
        return None;
    };
    let method = declaration(callee, semantic)?;
    if !matches!(method.kind(), AstKind::ImportDefaultSpecifier(_)) {
        return None;
    }
    let AstKind::ImportDeclaration(import) = semantic.nodes().parent_kind(method.id())? else {
        return None;
    };
    let source = import.source.value.as_str();
    if !(source.starts_with("@salesforce/apex/")
        || source.starts_with("@salesforce/apexContinuation/"))
    {
        return None;
    }

    let argument = match call.arguments.as_slice() {
        [] => return None,
        [arg] => arg.as_expression()?,
        _ => return Some("Pass all Apex parameters in a single object."),
    };
    // Follow only one const initializer. Mutable bindings and computed values
    // may hold an object at runtime.
    let value = match argument {
        Expression::Identifier(id) => match declaration(id, semantic)?.kind() {
            AstKind::VariableDeclarator(var) if var.kind == VariableDeclarationKind::Const => {
                var.init.as_ref()?
            }
            _ => return None,
        },
        _ => argument,
    };
    invalid_value(value).then_some("Pass an object with named parameters to this Apex method.")
}
