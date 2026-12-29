//! Module policies shared by imports and re-exports.
use super::{ImportRule, Target};
use crate::rules::options::Options;
use oxc_ast::ast::{
    Expression, ImportDeclarationSpecifier, ImportExpression, ModuleExportName, Statement,
};
use oxc_ast_visit::{Visit, walk};
use oxc_parser::ParserReturn;
use oxc_span::GetSpan;

fn supported(name: &ModuleExportName<'_>) -> bool {
    let ModuleExportName::IdentifierName(id) = name else {
        return false;
    };
    matches!(
        id.name.as_str(),
        "LightningElement"
            | "api"
            | "track"
            | "wire"
            | "getComponentDef"
            | "getComponentConstructor"
            | "isComponentConstructor"
            | "createContextProvider"
            | "readonly"
            | "register"
            | "setFeatureFlagForTest"
            | "unwrap"
            | "hydrateComponent"
            | "buildCustomElementConstructor"
            | "createElement"
            | "LightningHTMLElement"
            | "renderComponent"
            | "Mosaic"
    )
}

fn restricted(source: &str, namespaces: &[String]) -> bool {
    let Some((ns, _)) = source.split_once('/') else {
        return false;
    };
    !matches!(ns, "." | "..") && namespaces.iter().any(|n| n == ns)
}

struct Dynamic<'s, F> {
    namespaces: &'s [String],
    report: F,
}
impl<'a, F: FnMut(&str, u32)> Visit<'a> for Dynamic<'_, F> {
    fn visit_import_expression(&mut self, node: &ImportExpression<'a>) {
        let source = match &node.source {
            Expression::StringLiteral(s) => Some(s.value),
            Expression::TemplateLiteral(t) if t.is_no_substitution_template() => t.quasi(),
            _ => None,
        };
        if let Some(source) = source.filter(|s| restricted(s, self.namespaces)) {
            (self.report)(source.as_str(), node.span.start);
        }
        walk::walk_import_expression(self, node);
    }
}

pub(super) fn scan(
    rules: &[&ImportRule],
    parsed: &ParserReturn<'_>,
    options: &Options,
    report: &mut impl FnMut(&ImportRule, &str, u32),
) {
    let namespaces = &options.restricted_namespaces.namespaces;
    let deprecated = &options.deprecated_modules.deprecated;
    let api = rules.iter().find(|r| matches!(r.target, Target::Api));
    let banned = rules
        .iter()
        .find(|r| matches!(r.target, Target::Restricted));
    let old = rules
        .iter()
        .find(|r| matches!(r.target, Target::Deprecated));
    if let Some(rule) = banned.filter(|_| !parsed.module_record.dynamic_imports.is_empty()) {
        Dynamic {
            namespaces,
            report: |s: &str, pos| report(rule, s, pos),
        }
        .visit_program(&parsed.program);
    }
    for stmt in &parsed.program.body {
        let source = match stmt {
            Statement::ImportDeclaration(d) => &d.source,
            Statement::ExportAllDeclaration(d) => &d.source,
            Statement::ExportNamedDeclaration(d) => {
                let Some(s) = &d.source else { continue };
                s
            }
            _ => continue,
        }
        .value
        .as_str();
        let start = stmt.span().start;
        if let Some(rule) = banned.filter(|_| restricted(source, namespaces)) {
            report(rule, source, start);
        }
        if let Some(rule) = old.filter(|_| deprecated.iter().any(|m| m == source)) {
            report(rule, source, start);
        }
        let Some(rule) = api.filter(|_| source == "lwc") else {
            continue;
        };
        match stmt {
            Statement::ImportDeclaration(d)
                if d.specifiers.as_ref().is_some_and(|v| !v.is_empty()) =>
            {
                for spec in d.specifiers.iter().flatten() {
                    if !matches!(spec,ImportDeclarationSpecifier::ImportSpecifier(s) if supported(&s.imported))
                    {
                        report(rule, source, spec.span().start);
                    }
                }
            }
            Statement::ExportNamedDeclaration(d) if !d.specifiers.is_empty() => {
                for spec in &d.specifiers {
                    if !supported(&spec.local) {
                        report(rule, source, spec.span.start);
                    }
                }
            }
            _ => report(rule, source, start),
        }
    }
}
