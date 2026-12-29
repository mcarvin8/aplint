//! Module policies shared by imports and re-exports.
use super::{ImportRule, Target};
use crate::rules::options::{ModuleUpgrade, NewerVersions, Options};
use oxc_ast::ast::Program;
use oxc_ast::ast::{
    Expression, ImportDeclaration, ImportDeclarationSpecifier, ImportExpression, ModuleExportName,
    Statement,
};
use oxc_ast_visit::{Visit, walk};
use oxc_parser::ParserReturn;
use oxc_span::GetSpan;
use regex::Regex;
use std::{collections::BTreeSet, sync::LazyLock};

pub(super) fn upgrade(
    import: &ImportDeclaration<'_>,
    options: &NewerVersions,
    mut report: impl FnMut(&str, u32),
) {
    static GRAPHQL: LazyLock<ModuleUpgrade> = LazyLock::new(|| ModuleUpgrade {
        replacement: "lightning/graphql".into(),
        message: "Consider lightning/graphql unless you need Mobile Offline.".into(),
        removed_exports: vec!["refreshGraphQL".into()],
    });
    let source = import.source.value.as_str();
    let upgrade = match options.modules_with_newer_versions.get(source) {
        Some(custom) => custom,
        None if source == "lightning/uiGraphQLApi" => &GRAPHQL,
        None => return,
    };
    report(&upgrade.message, import.span.start);
    for spec in import.specifiers.iter().flatten() {
        let ImportDeclarationSpecifier::ImportSpecifier(named) = spec else {
            continue;
        };
        let ModuleExportName::IdentifierName(id) = &named.imported else {
            continue;
        };
        if upgrade
            .removed_exports
            .iter()
            .any(|s| s == id.name.as_str())
        {
            let mut message = format!("{} does not export {}.", upgrade.replacement, id.name);
            if id.name == "refreshGraphQL" {
                message.push_str(" Use refresh on the wire adapter result.");
            }
            report(&message, named.span.start);
        }
    }
}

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

pub(super) fn directives<'a>(
    rules: &[&ImportRule],
    program: &Program<'a>,
    path: &str,
    options: &Options,
    report: &mut impl FnMut(&ImportRule, &str, u32),
) -> BTreeSet<(usize, &'a str)> {
    let rule = rules
        .iter()
        .find(|r| matches!(r.target, Target::InlineDisable));
    let mut disabled = BTreeSet::new();
    let src = program.source_text;
    for comment in program.comments.iter().filter(|c| c.is_line()) {
        let text = comment.content_span().source_text(src).trim();
        let (names, next) = if let Some(names) = text.strip_prefix("eslint-disable-next-line") {
            (names, true)
        } else if let Some(names) = text.strip_prefix("eslint-disable-line") {
            (names, false)
        } else {
            continue;
        };
        if names.is_empty() {
            continue;
        }
        // The plugin anchors all reports at the beginning of the directive line.
        let line = src[..comment.span.start as usize]
            .rfind('\n')
            .map_or(0, |i| i + 1);
        // Only explicitly named ESLint aliases suppress native LWC findings.
        if names.starts_with(char::is_whitespace) {
            let target = if next {
                let end = comment.span.end as usize;
                src[end..].find('\n').map(|i| end + i + 1)
            } else {
                Some(line)
            };
            if let Some(target) = target {
                let list = names.split_once(" --").map_or(names, |(list, _)| list);
                disabled.extend(list.split(',').map(|name| (target, name.trim())));
            }
        }
        let Some(rule) = rule else { continue };
        for name in names.split(',').map(str::trim) {
            if !options
                .inline_disable_whitelist
                .get(name)
                .is_some_and(|paths| paths.is_match(path))
            {
                report(rule, name, line as u32);
            }
        }
    }
    disabled
}

fn hint<'a>(program: &Program<'a>, node: &ImportExpression<'_>) -> Option<&'a str> {
    let end = node.source.span().end;
    let i = program.comments.partition_point(|c| c.span.start < end);
    let comment = program.comments.get(i)?;
    let src = program.source_text;
    // Only the first comment before the next token belongs to this argument.
    if !src[end as usize..comment.span.start as usize]
        .trim_start()
        .is_empty()
    {
        return None;
    }
    Some(comment.content_span().source_text(src).trim())
}

fn validate_hint(text: &str, literal: bool, mut report: impl FnMut(&str)) {
    static HINT: LazyLock<Regex> =
        LazyLock::new(|| Regex::new(r#"^"([^\s"]+)"\s*:\s*"([^"]*)"$"#).unwrap());
    let Some(parts) = HINT.captures(text) else {
        report("expected a quoted hint key and value");
        return;
    };
    if !literal {
        report("hints require a literal module name");
    }
    if &parts[1] != "@salesforce/client/formFactor" || !matches!(&parts[2], "SMALL" | "LARGE") {
        report("use @salesforce/client/formFactor with SMALL or LARGE");
    }
}

struct Dynamic<'s, 'a, F> {
    program: &'s Program<'a>,
    banned: Option<&'s ImportRule>,
    value: Option<&'s ImportRule>,
    hints: Option<&'s ImportRule>,
    namespaces: &'s [String],
    report: F,
}
impl<'a, F: FnMut(&ImportRule, &str, u32)> Visit<'a> for Dynamic<'_, 'a, F> {
    fn visit_import_expression(&mut self, node: &ImportExpression<'a>) {
        let source = match &node.source {
            Expression::StringLiteral(s) => Some(s.value),
            Expression::TemplateLiteral(t) if t.is_no_substitution_template() => t.quasi(),
            _ => None,
        };
        let pos = node.span.start;
        if let (Some(rule), Some(source)) = (self.banned, source) {
            if restricted(&source, self.namespaces) {
                (self.report)(rule, source.as_str(), pos);
            }
        }
        if let Some(rule) = self
            .value
            .filter(|_| !node.source.is_literal() && !node.source.is_no_substitution_template())
        {
            (self.report)(rule, "computed module name", pos);
        }
        if let Some(rule) = self.hints {
            if let Some(text) = hint(self.program, node) {
                validate_hint(text, node.source.is_literal(), |reason| {
                    (self.report)(rule, reason, pos)
                });
            }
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
    if !parsed.module_record.dynamic_imports.is_empty() {
        let value = rules
            .iter()
            .copied()
            .find(|r| matches!(r.target, Target::DynamicValue));
        let hints = rules
            .iter()
            .copied()
            .find(|r| matches!(r.target, Target::Hint));
        if [banned.copied(), value, hints].iter().any(Option::is_some) {
            Dynamic {
                program: &parsed.program,
                namespaces,
                banned: banned.copied(),
                value,
                hints,
                report: &mut *report,
            }
            .visit_program(&parsed.program);
        }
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
