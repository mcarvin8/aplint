//! Native checks on JavaScript and TypeScript in Lightning Web Component modules.
use super::{Category, Meta, Rule, Severity};
use crate::diagnostic::Diagnostic;
use oxc_allocator::Allocator;
use oxc_ast::ast::{ImportDeclarationSpecifier, ModuleExportName, Statement};
use oxc_parser::{ParseOptions, Parser};
mod expressions;
mod policy;
use oxc_span::SourceType;
use std::path::Path;

#[derive(Clone, Copy)]
enum Target {
    Source(fn(&str) -> bool),
    Module(&'static str),
    Named(&'static str, &'static str),
    Api,
    Deprecated,
    Restricted,
    NewerVersion,
    DynamicValue,
    InlineDisable,
    Hint,
}

struct ImportRule {
    meta: &'static Meta,
    aliases: &'static [&'static str],
    target: Target,
}

impl Rule for ImportRule {
    fn meta(&self) -> &'static Meta {
        self.meta
    }
}

macro_rules! import_rule {
    ($code:literal,$name:literal,$description:literal,$matches:expr) => {
        import_rule!($code, $name, $description, $matches, "@lwc/lwc-platform/")
    };
    ($code:literal,$name:literal,$description:literal,$matches:expr,$prefix:literal) => {
        ImportRule {
            meta: &Meta {
                code: $code,
                name: $name,
                category: Category::Lwc,
                severity: Severity::Warning,
                description: $description,
                kinds: &[],
            },
            aliases: &[concat!($prefix, $name)],
            target: $matches,
        }
    };
}

static CATALOG: [ImportRule; 30] = [
    import_rule!(
        "LW002",
        "newer-version-available",
        "Review imports with newer module versions available.",
        Target::NewerVersion,
        "@lwc/lwc/"
    ),
    import_rule!(
        "LP007",
        "no-dynamic-import-identifier",
        "Use a literal module path for dynamic imports.",
        Target::DynamicValue
    ),
    import_rule!(
        "LP009",
        "no-inline-disable",
        "Avoid disabling ESLint rules inline.",
        Target::InlineDisable
    ),
    import_rule!(
        "LP032",
        "valid-dynamic-import-hint",
        "Invalid dynamic import hint.",
        Target::Hint
    ),
    import_rule!(
        "LW008",
        "no-disallowed-lwc-imports",
        "Use supported named exports of lwc.",
        Target::Api,
        "@lwc/lwc/"
    ),
    import_rule!(
        "LP004",
        "no-create-context-provider",
        "Avoid importing createContextProvider from lwc.",
        Target::Named("lwc", "createContextProvider")
    ),
    import_rule!(
        "LP005",
        "no-deprecated-module-import",
        "Avoid importing or re-exporting a deprecated module.",
        Target::Deprecated
    ),
    import_rule!(
        "LP027",
        "no-lds-aura-controller-method",
        "Avoid importing UnstableAuraControllerMethod from the LDS Aura controller.",
        Target::Named(
            "force/ldsAuraControllerMethod",
            "UnstableAuraControllerMethod"
        )
    ),
    import_rule!(
        "LP029",
        "no-restricted-namespaces",
        "Avoid importing or re-exporting a restricted namespace.",
        Target::Restricted
    ),
    import_rule!(
        "LP002",
        "no-aura-libs",
        "Avoid importing Aura libraries in Lightning Web Components.",
        Target::Source(|s| {
            let word = |v: &str| {
                !v.is_empty() && v.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_')
            };
            s.split_once(':')
                .is_some_and(|(ns, name)| word(ns) && word(name))
        })
    ),
    // Upstream checks prefixes, including names without a slash after the prefix.
    import_rule!(
        "LP003",
        "no-community-import",
        "Community imports restrict this component to Experience Builder sites.",
        Target::Source(|s| s.starts_with("@salesforce/community"))
    ),
    import_rule!(
        "LP010",
        "no-interop",
        "Avoid whole-module and default imports from aura.",
        Target::Module("aura")
    ),
    import_rule!(
        "LP011",
        "no-interop-create",
        "Avoid importing createComponent from Aura.",
        Target::Named("aura", "createComponent")
    ),
    import_rule!(
        "LP012",
        "no-interop-dispatch",
        "Avoid importing dispatchGlobalEvent from Aura.",
        Target::Named("aura", "dispatchGlobalEvent")
    ),
    import_rule!(
        "LP013",
        "no-interop-execute",
        "Avoid importing executeGlobalController from Aura.",
        Target::Named("aura", "executeGlobalController")
    ),
    import_rule!(
        "LP014",
        "no-interop-execute-controller-with-client-def",
        "Avoid importing executeControllerWithClientSideActionDef from Aura.",
        Target::Named("aura", "executeControllerWithClientSideActionDef")
    ),
    import_rule!(
        "LP015",
        "no-interop-execute-privileged",
        "Avoid importing unstable_executeGlobalControllerPrivileged from Aura.",
        Target::Named("aura", "unstable_executeGlobalControllerPrivileged")
    ),
    import_rule!(
        "LP016",
        "no-interop-execute-raw-response",
        "Avoid importing executeGlobalControllerRawResponse from Aura.",
        Target::Named("aura", "executeGlobalControllerRawResponse")
    ),
    import_rule!(
        "LP017",
        "no-interop-execute-with-callback",
        "Avoid importing executeGlobalControllerWithCallback from Aura.",
        Target::Named("aura", "executeGlobalControllerWithCallback")
    ),
    import_rule!(
        "LP018",
        "no-interop-get-event",
        "Avoid importing getEventDef from Aura.",
        Target::Named("aura", "getEventDef")
    ),
    import_rule!(
        "LP019",
        "no-interop-get-module",
        "Avoid importing getModule from Aura.",
        Target::Named("aura", "getModule")
    ),
    import_rule!(
        "LP020",
        "no-interop-is-external-definition",
        "Avoid importing isExternalDefinition from Aura.",
        Target::Named("aura", "isExternalDefinition")
    ),
    import_rule!(
        "LP021",
        "no-interop-load-definitions",
        "Avoid importing unstable_loadComponentDefs from Aura.",
        Target::Named("aura", "unstable_loadComponentDefs")
    ),
    import_rule!(
        "LP022",
        "no-interop-module-instrumentation",
        "Avoid whole-module and default imports from aura-instrumentation.",
        Target::Module("aura-instrumentation")
    ),
    import_rule!(
        "LP023",
        "no-interop-module-storage",
        "Avoid whole-module and default imports from aura-storage.",
        Target::Module("aura-storage")
    ),
    import_rule!(
        "LP024",
        "no-interop-register",
        "Avoid importing registerModule from Aura.",
        Target::Named("aura", "registerModule")
    ),
    import_rule!(
        "LP025",
        "no-interop-render",
        "Avoid importing renderComponent from Aura.",
        Target::Named("aura", "renderComponent")
    ),
    import_rule!(
        "LP026",
        "no-interop-sanitize",
        "Avoid importing sanitizeDOM from Aura.",
        Target::Named("aura", "sanitizeDOM")
    ),
    import_rule!(
        "LP030",
        "no-site-import",
        "Site imports restrict this component to Experience Builder sites.",
        Target::Source(|s| s.starts_with("@salesforce/site"))
    ),
    import_rule!(
        "LP031",
        "no-wire-service",
        "Avoid importing the legacy wire-service module.",
        Target::Source(|s| s == "wire-service")
    ),
];

pub(super) fn rules() -> impl Iterator<Item = &'static dyn Rule> {
    CATALOG
        .iter()
        .map(|r| r as &dyn Rule)
        .chain(expressions::rules())
}

pub(super) fn aliases(code: &str) -> &'static [&'static str] {
    CATALOG
        .iter()
        .find(|r| r.meta.code == code)
        .map_or_else(|| expressions::aliases(code), |r| r.aliases)
}

/// Only JS and TS implementation modules directly inside lwc/<bundle>/ are in scope.
pub(crate) fn bundle(path: &Path) -> Option<&str> {
    match path.extension()?.to_str()? {
        "js" => {}
        "ts" if !path.file_name()?.to_str()?.ends_with(".d.ts") => {}
        _ => return None,
    }
    let dir = path.parent()?;
    if dir.parent()?.file_name()? != "lwc" {
        return None;
    }
    let name = dir.file_name()?.to_str()?;
    (!matches!(name, "__tests__" | "__mocks__" | "node_modules")).then_some(name)
}

pub(crate) struct Scanner {
    imports: Vec<&'static ImportRule>,
    expressions: expressions::Checks,
}
impl Scanner {
    pub(crate) fn new(rules: &[&dyn Rule]) -> Self {
        Self {
            imports: CATALOG
                .iter()
                .filter(|entry| rules.iter().any(|r| r.meta().code == entry.meta.code))
                .collect(),
            expressions: expressions::Checks::new(rules),
        }
    }

    pub(crate) fn applies(&self, path: &Path) -> bool {
        (!self.imports.is_empty() || self.expressions.enabled()) && bundle(path).is_some()
    }

    pub(crate) fn scan(
        &self,
        path: &str,
        src: &str,
        options: &super::options::Options,
        metadata: Option<&super::metadata::Scanner>,
    ) -> Vec<Diagnostic> {
        let source_type = if path.ends_with(".ts") {
            SourceType::ts()
        } else {
            SourceType::mjs()
        };
        let arena = Allocator::default();
        let parsed = Parser::new(&arena, src, source_type)
            .with_options(ParseOptions {
                preserve_parens: false,
                ..Default::default()
            })
            .parse();
        let mut hits = Vec::new();
        let mut report = |rule: &ImportRule, source: &str, offset: u32| {
            hits.push((
                offset,
                rule.meta,
                match rule.target {
                    Target::NewerVersion => source.to_owned(),
                    _ => format!("{} ({source})", rule.meta.description),
                },
            ));
        };
        let disabled =
            policy::directives(&self.imports, &parsed.program, path, options, &mut report);
        policy::scan(&self.imports, &parsed, options, &mut report);
        for statement in &parsed.program.body {
            let Statement::ImportDeclaration(import) = statement else {
                continue;
            };
            let source = import.source.value.as_str();
            let specs = import
                .specifiers
                .as_ref()
                .map(|v| v.as_slice())
                .unwrap_or_default();
            let mut module_rule = None;
            for rule in &self.imports {
                match rule.target {
                    Target::NewerVersion => {
                        policy::upgrade(import, &options.newer_versions, |message, pos| {
                            report(rule, message, pos)
                        })
                    }
                    Target::Source(matches) if matches(source) => {
                        report(rule, source, import.span.start)
                    }
                    Target::Module(module) if source == module => {
                        if specs.is_empty() {
                            report(rule, source, import.span.start);
                        }
                        module_rule = Some(*rule);
                    }
                    _ => {}
                }
            }
            for spec in specs {
                use ImportDeclarationSpecifier::*;
                match spec {
                    ImportSpecifier(named) => {
                        // ESLint checks Identifier.name, excluding quoted export names.
                        let ModuleExportName::IdentifierName(id) = &named.imported else {
                            continue;
                        };
                        if let Some(rule) = self.imports.iter().find(|r| {
                            matches!(r.target,
                            Target::Named(module, export) if source == module && id.name == export)
                        }) {
                            report(rule, source, id.span.start);
                        }
                    }
                    ImportDefaultSpecifier(default) => {
                        if let Some(rule) = module_rule {
                            report(rule, source, default.span.start);
                        }
                    }
                    ImportNamespaceSpecifier(ns) => {
                        if let Some(rule) = module_rule {
                            report(rule, source, ns.span.start);
                        }
                    }
                }
            }
        }
        if let Some(scanner) = metadata
            && parsed.errors.is_empty()
        {
            for statement in &parsed.program.body {
                if let Statement::ImportDeclaration(import) = statement
                    && let Some((meta, message)) = scanner.check_import(path, import, options)
                {
                    hits.push((import.source.span.start + 1, meta, message));
                }
            }
        }
        if self.expressions.enabled() {
            self.expressions.scan(&parsed.program, &mut hits);
        }
        super::javascript::diagnostics(path, src, hits, &disabled)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn typescript_parser_preserves_javascript_fixture_findings() {
        let rules = rules().collect::<Vec<_>>();
        let scanner = Scanner::new(&rules);
        let options = Default::default();
        for rule in rules {
            let code = rule.meta().code;
            let src = std::fs::read_to_string(format!("tests/fixtures/rules/{code}.js")).unwrap();
            let findings = |path: &str| {
                scanner
                    .scan(path, &src, &options, None)
                    .into_iter()
                    .map(|d| (d.code, d.line, d.column))
                    .collect::<Vec<_>>()
            };
            assert_eq!(
                findings("lwc/card/card.ts"),
                findings("lwc/card/card.js"),
                "{code}"
            );
        }
    }

    #[test]
    fn typescript_decorators_and_apex_calls() {
        let scanner = Scanner::new(&rules().collect::<Vec<_>>());
        let src = r#"import { LightningElement, api, wire } from 'lwc';
import type { Account } from './types';
import find from '@salesforce/apex/Search.find';
import 'wire-service';
export default class Card extends LightningElement {
    @api title!: string;
    @wire(find) accounts?: Account[];
    @wire() invalid?: Account;
    run(term: string): void {
        find(term);
        find('Acme');
        new Event('ready');
    }
}"#;
        let arena = Allocator::default();
        let parsed = Parser::new(&arena, src, SourceType::ts()).parse();
        assert!(parsed.errors.is_empty(), "{:?}", parsed.errors);
        let hits = scanner.scan("lwc/card/card.ts", src, &Default::default(), None);
        let mut codes = hits
            .iter()
            .map(|d| (d.code.as_ref(), d.line))
            .collect::<Vec<_>>();
        codes.sort_unstable();
        assert_eq!(
            codes,
            [("LP031", 4), ("LT004", 11), ("LW019", 12), ("LW031", 8)]
        );
    }

    #[test]
    fn import_only_selection_skips_semantic_analysis() {
        let imports = CATALOG
            .iter()
            .map(|rule| rule as &dyn Rule)
            .collect::<Vec<_>>();
        let scanner = Scanner::new(&imports);
        assert!(scanner.applies(Path::new("lwc/card/card.js")));
        assert!(!scanner.expressions.enabled());
    }
}
