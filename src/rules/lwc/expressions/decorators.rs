//! LWC ESLint matches decorator identifiers by spelling, including unbound names.
use super::{API, Meta, TRACK, UPPER};
use oxc_ast::ast::{Class, ClassElement, Expression, MethodDefinitionKind, PropertyKey};
use oxc_span::GetSpan;
use std::collections::HashSet;

type Hits = Vec<(u32, &'static Meta, String)>;

pub(super) struct Checks {
    pub reassign: bool,
    pub upper: bool,
    pub api: bool,
    pub track: bool,
}

impl Checks {
    pub fn enabled(&self) -> bool {
        self.reassign || self.upper || self.api || self.track
    }

    pub fn scan<'a>(
        &self,
        class: &'a Class<'_>,
        hits: &mut Hits,
        properties: &mut HashSet<(u32, &'a str)>,
    ) {
        let mut seen = HashSet::new();
        for decorator in &class.decorators {
            self.validate_target(&decorator.expression, decorator.span.start, false, hits);
        }
        for member in &class.body.body {
            let (decorators, is_static, value) = match member {
                ClassElement::PropertyDefinition(field) => {
                    (&field.decorators, field.r#static, field.value.as_ref())
                }
                ClassElement::MethodDefinition(method) => {
                    (&method.decorators, method.r#static, None)
                }
                ClassElement::AccessorProperty(accessor) => {
                    (&accessor.decorators, accessor.r#static, None)
                }
                _ => continue,
            };
            let mut public = false;
            for decorator in decorators {
                let expr = &decorator.expression;
                let start = decorator.span.start;
                self.validate_target(
                    expr,
                    start,
                    matches!(member, ClassElement::PropertyDefinition(_)) && !is_static,
                    hits,
                );
                if expr.is_specific_id("api") {
                    public = true;
                    if self.api && is_static {
                        hits.push((start, API.0, "Remove @api from this static member.".into()));
                    }
                }
            }
            if !public {
                continue;
            }
            let Some(key) = member.property_key() else {
                continue;
            };
            let name = match key {
                PropertyKey::StaticIdentifier(id) => id.name.as_str(),
                PropertyKey::Identifier(id) => id.name.as_str(),
                _ => continue,
            };
            if self.reassign
                && !matches!(
                    member.method_definition_kind(),
                    Some(MethodDefinitionKind::Method | MethodDefinitionKind::Constructor)
                )
            {
                properties.insert((class.body.span.start, name));
            }
            // Upstream reports naming violations on the class body, once per member.
            if self.upper
                && name
                    .chars()
                    .next()
                    .is_some_and(|c| c.to_uppercase().eq([c]))
            {
                hits.push((
                    class.body.span.start,
                    UPPER.0,
                    format!("Start the public name '{name}' with a lowercase letter."),
                ));
            }
            if !self.api {
                continue;
            }
            if !seen.insert(name) {
                hits.push((
                    member.span().start,
                    API.0,
                    format!("Duplicate public member '{name}'."),
                ));
            }
            if let Some(reason) = invalid_name(name) {
                hits.push((
                    key.span().start,
                    API.0,
                    format!("Invalid public name '{name}'. {reason}"),
                ));
            }
            if let Some(Expression::BooleanLiteral(literal)) = value {
                if literal.value {
                    hits.push((
                        literal.span.start,
                        API.0,
                        format!("Initialize the public boolean '{name}' to false."),
                    ));
                }
            }
        }
    }

    fn validate_target(
        &self,
        expr: &Expression<'_>,
        start: u32,
        instance_field: bool,
        hits: &mut Hits,
    ) {
        if let Expression::CallExpression(call) = expr {
            if self.api && call.callee.is_specific_id("api") {
                hits.push((start, API.0, "Use @api without parentheses.".into()));
            }
            if self.track && call.callee.is_specific_id("track") {
                hits.push((start, TRACK.0, "Use @track without parentheses.".into()));
            }
        } else if self.track && !instance_field && expr.is_specific_id("track") {
            hits.push((
                start,
                TRACK.0,
                "Apply @track only to instance fields.".into(),
            ));
        }
    }
}

fn invalid_name(name: &str) -> Option<&'static str> {
    match name {
        "slot" | "part" | "dataset" => Some("This name is reserved."),
        "bgcolor" | "accesskey" | "contenteditable" | "contextmenu" | "tabindex" | "maxlength"
        | "maxvalue" => Some("Use the camelCase HTML property name."),
        _ if name.starts_with("on") && name == name.to_lowercase() => {
            Some("Lowercase names starting with 'on' are reserved for event handlers.")
        }
        _ if name
            .strip_prefix("data")
            .is_some_and(|s| s.as_bytes().first().is_some_and(u8::is_ascii_uppercase)) =>
        {
            Some("This name conflicts with a data-* attribute.")
        }
        _ => None,
    }
}
