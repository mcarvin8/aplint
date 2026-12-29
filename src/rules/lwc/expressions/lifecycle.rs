//! Public property writes and constructor-time attribute reflection.
use super::{ATTRIBUTES, DEPRECATED, Meta};
use oxc_ast::{
    AstKind,
    ast::{
        AssignmentExpression, AssignmentTarget, Class, ClassElement, Expression,
        ImportDeclarationSpecifier, MethodDefinitionKind, ModuleExportName, Program, PropertyKey,
        Statement,
    },
};
use oxc_semantic::{AstNode, Semantic};
use std::collections::HashSet;

pub(super) fn reassigned<'a>(
    expr: &'a AssignmentExpression<'_>,
    node: &AstNode<'_>,
    semantic: &Semantic<'_>,
    public: &HashSet<(u32, &str)>,
) -> Option<&'a str> {
    let name = match &expr.left {
        AssignmentTarget::StaticMemberExpression(m)
            if matches!(m.object, Expression::ThisExpression(_)) =>
        {
            m.property.name.as_str()
        }
        AssignmentTarget::ComputedMemberExpression(m)
            if matches!(m.object, Expression::ThisExpression(_)) =>
        {
            let Expression::Identifier(id) = &m.expression else {
                return None;
            };
            id.name.as_str()
        }
        _ => return None,
    };
    // Arrows inherit this. A nested function or class introduces its own receiver.
    let nodes = semantic.nodes();
    for ancestor in nodes.ancestors(node.id()) {
        match ancestor.kind() {
            AstKind::Function(_)
                if !matches!(
                    nodes.parent_kind(ancestor.id()),
                    Some(AstKind::MethodDefinition(_))
                ) =>
            {
                return None;
            }
            AstKind::ClassBody(body) => {
                return public.contains(&(body.span.start, name)).then_some(name);
            }
            _ => {}
        }
    }
    None
}

pub(super) fn base_class<'a>(program: &'a Program<'_>) -> Option<&'a str> {
    let import = program.body.iter().find_map(|stmt| match stmt {
        Statement::ImportDeclaration(d) if d.source.value == "lwc" => Some(d),
        _ => None,
    })?;
    import.specifiers.as_ref()?.iter().find_map(|spec| {
        let ImportDeclarationSpecifier::ImportSpecifier(named) = spec else {
            return None;
        };
        let ModuleExportName::IdentifierName(id) = &named.imported else {
            return None;
        };
        (id.name == "LightningElement").then_some(named.local.name.as_str())
    })
}

pub(super) fn deprecated(class: &Class<'_>, hits: &mut Vec<(u32, &'static Meta, String)>) {
    for member in &class.body.body {
        let Some(PropertyKey::StaticIdentifier(key)) = member.property_key() else {
            continue;
        };
        let flagged = match member {
            ClassElement::PropertyDefinition(field) => {
                field.r#static && key.name == "observedAttributes"
            }
            ClassElement::MethodDefinition(method) => matches!(
                (method.kind, method.r#static, key.name.as_str()),
                (MethodDefinitionKind::Get, true, "observedAttributes")
                    | (
                        MethodDefinitionKind::Method,
                        false,
                        "attributeChangedCallback"
                    )
            ),
            _ => false,
        };
        if flagged {
            let message = format!(
                "{} is deprecated. Use a getter and setter to observe attribute changes.",
                key.name
            );
            hits.push((class.span.start, DEPRECATED.0, message));
        }
    }
}

pub(super) fn constructor(class: &Class<'_>, hits: &mut Vec<(u32, &'static Meta, String)>) {
    let members = &class.body.body;
    let Some(body) = members.iter().find_map(|member| match member {
        ClassElement::MethodDefinition(m) if m.kind == MethodDefinitionKind::Constructor => {
            m.value.body.as_ref()
        }
        _ => None,
    }) else {
        return;
    };
    // Fields and accessor pairs override the inherited reflected property.
    let overrides: HashSet<_> = members
        .iter()
        .filter_map(|member| {
            let key = match member {
                ClassElement::PropertyDefinition(field) => &field.key,
                ClassElement::MethodDefinition(method)
                    if matches!(
                        method.kind,
                        MethodDefinitionKind::Get | MethodDefinitionKind::Set
                    ) =>
                {
                    &method.key
                }
                _ => return None,
            };
            let PropertyKey::StaticIdentifier(id) = key else {
                return None;
            };
            Some(id.name.as_str())
        })
        .collect();
    for stmt in &body.statements {
        let Statement::ExpressionStatement(stmt) = stmt else {
            continue;
        };
        let Expression::AssignmentExpression(expr) = &stmt.expression else {
            continue;
        };
        let AssignmentTarget::StaticMemberExpression(m) = &expr.left else {
            continue;
        };
        let name = m.property.name.as_str();
        if !matches!(m.object, Expression::ThisExpression(_)) || !reflects(name) {
            continue;
        }
        if !overrides.contains(name) {
            let message = format!(
                "Move the assignment to '{name}' out of the constructor or declare a class property."
            );
            hits.push((expr.span.start, ATTRIBUTES.0, message));
        }
    }
}

// Reflected LightningElement properties in the pinned LWC plugin.
fn reflects(name: &str) -> bool {
    matches!(
        name,
        "accessKey"
            | "dir"
            | "draggable"
            | "hidden"
            | "id"
            | "lang"
            | "spellcheck"
            | "tabIndex"
            | "title"
            | "role"
            | "ariaActiveDescendant"
            | "ariaAtomic"
            | "ariaAutoComplete"
            | "ariaBusy"
            | "ariaChecked"
            | "ariaColCount"
            | "ariaColIndex"
            | "ariaColSpan"
            | "ariaControls"
            | "ariaCurrent"
            | "ariaDescribedBy"
            | "ariaDetails"
            | "ariaDisabled"
            | "ariaErrorMessage"
            | "ariaExpanded"
            | "ariaFlowTo"
            | "ariaHasPopup"
            | "ariaHidden"
            | "ariaInvalid"
            | "ariaKeyShortcuts"
            | "ariaLabel"
            | "ariaLabelledBy"
            | "ariaLevel"
            | "ariaLive"
            | "ariaModal"
            | "ariaMultiLine"
            | "ariaMultiSelectable"
            | "ariaOrientation"
            | "ariaOwns"
            | "ariaPlaceholder"
            | "ariaPosInSet"
            | "ariaPressed"
            | "ariaReadOnly"
            | "ariaRelevant"
            | "ariaRequired"
            | "ariaRoleDescription"
            | "ariaRowCount"
            | "ariaRowIndex"
            | "ariaRowSpan"
            | "ariaSelected"
            | "ariaSetSize"
            | "ariaSort"
            | "ariaValueMax"
            | "ariaValueMin"
            | "ariaValueNow"
            | "ariaValueText"
    )
}
