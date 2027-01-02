//! aplint: a fast Salesforce linter written in Rust.
//!
//! Use [`Workspace`] to scan projects on disk. For a single source string, use [`Linter`].
//!
//! ```
//! use aplint::{Linter, rules};
//!
//! let linter = Linter::new(rules::all());
//! let diags = linter.lint("Foo.cls", "public class Foo { void m() { try { x(); } catch (Exception e) { } } }");
//! assert!(diags.iter().any(|d| d.rule == "EmptyCatchBlock"));
//! ```

mod baseline;
mod cli;
pub mod config;
pub mod cpd;
pub mod diagnostic;
pub mod fix;
pub mod flow;
mod lsp;
pub mod metadata;
#[cfg(feature = "bench-internals")]
#[doc(hidden)]
pub use lsp::benchmark_session;
pub mod manifest;
mod migrate;
mod project;
pub mod rules;
pub mod sarif;
mod suppress;
pub mod workspace;
mod xpath;

pub use cli::run_cli;
pub use workspace::{Workspace, WorkspaceResult};

use diagnostic::Diagnostic;
use rules::{Ctx, Rule, options::Options};
use std::cell::RefCell;
use tree_sitter::{Language, Node, Parser, Tree};

thread_local! {
    static PARSER: RefCell<Parser> = RefCell::new({
        let mut p = Parser::new();
        p.set_language(&language()).expect("load Apex grammar");
        p
    });
}

/// The tree-sitter Apex grammar.
pub fn language() -> Language {
    tree_sitter_sfapex::apex::LANGUAGE.into()
}

/// Parse Apex source with this thread's cached parser.
pub fn parse(src: &str) -> Option<Tree> {
    PARSER.with(|p| p.borrow_mut().parse(src, None))
}

/// Owned source and its matching syntax tree, reusable across indexing and linting.
pub struct ApexFile {
    src: String,
    tree: Tree,
}

impl ApexFile {
    /// Parse an Apex file once.
    pub fn new(src: String) -> Option<Self> {
        let tree = parse(&src)?;
        Some(Self { src, tree })
    }
}

/// Whether the path denotes an Apex class or trigger.
pub fn is_apex_path(p: &std::path::Path) -> bool {
    p.extension()
        .is_some_and(|e| e.eq_ignore_ascii_case("cls") || e.eq_ignore_ascii_case("trigger"))
}

/// A set of rules, prepared for linting many files. Cheap to share across threads.
pub struct Linter<'r> {
    rules: Vec<&'r dyn Rule>,
    xpath: xpath::Dispatch<'r>,
    custom: Option<&'r config::Config>,
    metadata: Option<Box<rules::metadata::Scanner>>,
    text: rules::regex::Scanner,
    lwc: rules::lwc::Scanner,
    aura: rules::aura::Scanner,
    options: Options,
    /// Indexed by node kind id: indexes into `rules` of the rules that want that kind.
    dispatch: Vec<Vec<usize>>,
    project: Option<std::borrow::Cow<'r, project::Project>>,
    /// Subflow cycles across the linted flows, for `CyclicSubflow`.
    subflows: Option<flow::subflows::Subflows>,
    /// Dataflow through subflows, for the dataflow rules.
    dataflow: Option<flow::taint::Dataflow>,
}

impl<'r> Linter<'r> {
    /// A linter with every rule's default options.
    pub fn new(rules: Vec<&'r dyn Rule>) -> Self {
        Self::with_options(rules, Options::default())
    }

    /// A linter with the given rule options.
    pub fn with_options(rules: Vec<&'r dyn Rule>, options: Options) -> Self {
        let lang = language();
        let count = lang.node_kind_count();
        let mut dispatch = vec![Vec::new(); count];
        // Map by name, not by `id_for_node_kind`, so aliased kinds that share a
        // name but have distinct ids are all covered.
        for (id, slot) in dispatch.iter_mut().enumerate() {
            let id = id as u16;
            if !lang.node_kind_is_named(id) {
                continue;
            }
            let Some(kind) = lang.node_kind_for_id(id) else {
                continue;
            };
            for (i, r) in rules.iter().enumerate() {
                if r.meta().kinds.contains(&kind) {
                    slot.push(i);
                }
            }
        }
        Linter {
            xpath: xpath::Dispatch::default(),
            custom: None,
            metadata: None,
            text: rules::regex::Scanner::new(&rules),
            lwc: rules::lwc::Scanner::new(&rules),
            aura: rules::aura::Scanner::new(&rules),
            rules,
            options,
            dispatch,
            project: None,
            subflows: None,
            dataflow: None,
        }
    }

    pub fn rules(&self) -> &[&'r dyn Rule] {
        &self.rules
    }

    /// True if a selected rule needs every flow read up front (see
    /// [`Linter::set_flows`]).
    pub fn needs_all_flows(&self) -> bool {
        self.rules
            .iter()
            .any(|r| matches!(r.meta().code, "AL701" | "AL708" | "AL709" | "AL710"))
    }

    /// Give the linter every flow in the workspace (`(path, source)` pairs,
    /// with the paths later passed to [`Linter::lint`]), so `CyclicSubflow`
    /// and the dataflow rules can follow subflow calls across files.
    pub fn set_flows(&mut self, flows: &[(String, String)]) {
        let has = |codes: &[&str]| self.rules.iter().any(|r| codes.contains(&r.meta().code));
        if has(&["AL701"]) {
            self.subflows = Some(flow::subflows::Subflows::build(flows));
        }
        if has(&["AL708", "AL709", "AL710"]) {
            self.dataflow = Some(flow::taint::Dataflow::build(flows));
        }
    }

    /// True if any selected rule checks flows.
    pub fn has_flow_rules(&self) -> bool {
        self.rules.iter().any(|r| r.meta().is_flow())
    }

    /// Whether a selected rule uses cross-file Apex references.
    pub fn needs_all_apex(&self) -> bool {
        self.rules.iter().any(|r| {
            matches!(r.meta().code, "AL310" | "AL417")
                || r.meta().category == rules::Category::Graph
        })
    }

    /// Index all Apex sources, including files omitted from diagnostic output.
    pub fn set_apex<S: AsRef<str> + Send>(
        &mut self,
        sources: impl rayon::iter::IntoParallelIterator<Item = S>,
    ) {
        use rayon::prelude::*;
        if !self.needs_all_apex() {
            return;
        }
        self.set_parsed_apex(
            sources
                .into_par_iter()
                .filter_map(|s| ApexFile::new(s.as_ref().to_owned())),
        );
    }

    /// Build the index from owned or borrowed syntax trees.
    pub fn set_parsed_apex<F: std::borrow::Borrow<ApexFile> + Send>(
        &mut self,
        files: impl rayon::iter::IntoParallelIterator<Item = F>,
    ) {
        use rayon::prelude::*;
        if !self.needs_all_apex() {
            return;
        }
        let project = files
            .into_par_iter()
            .fold(project::Project::default, |mut index, file| {
                self.record_apex(file.borrow(), &mut index);
                index
            })
            .reduce(project::Project::default, project::Project::merge);
        self.resolve_apex(project);
    }

    fn record_apex(&self, file: &ApexFile, index: &mut project::Project) {
        let methods = self.rules.iter().any(|r| r.meta().code == "AL310");
        let maps = self.rules.iter().any(|r| r.meta().code == "AL417");
        let ctx = Ctx::new(&file.src, "", &self.options);
        let root = file.tree.root_node();
        let graph = self
            .rules
            .iter()
            .any(|r| r.meta().category == rules::Category::Graph);
        if graph {
            index.graph.get_or_insert_with(Default::default).record(
                root,
                &ctx,
                self.rules
                    .iter()
                    .any(|r| matches!(r.meta().code, "GE002" | "GE003")),
            );
        }
        if methods {
            let mut refs = project::References::default();
            visit(root, &mut |n| refs.record(n, &ctx, index));
        } else if maps || graph {
            index.hierarchy(root, &ctx);
        }
    }

    fn resolve_apex(&mut self, mut project: project::Project) {
        let methods = self.rules.iter().any(|r| r.meta().code == "AL310");
        if methods {
            project.resolve();
        }
        project.finish();
        self.project = Some(std::borrow::Cow::Owned(project));
    }

    /// Resolve namespaced object types against lowercase metadata names from
    /// the Salesforce packages and lowercase external namespaces declared
    /// in `plugins.dependencies`. Call after indexing Apex.
    pub fn set_apex_schema(
        &mut self,
        objects: &std::collections::HashSet<String>,
        dependencies: &std::collections::HashSet<String>,
    ) {
        if let Some(project) = self.project.as_mut() {
            project.to_mut().resolve_schema(objects, dependencies);
        }
    }

    /// Register controllers referenced by Visualforce after indexing Apex.
    pub fn set_visualforce_controllers(&mut self, names: &[String]) {
        if let Some(project) = self.project.as_mut() {
            project.to_mut().controllers = names.iter().map(|s| project::simple(s)).collect();
        }
    }

    /// True if any selected rule checks Apex.
    pub fn has_apex_rules(&self) -> bool {
        !self.xpath.is_empty() || self.rules.iter().any(|r| r.meta().is_apex())
    }

    /// Whether a selected text or workspace metadata rule scans this file.
    pub fn has_text_rules_for(&self, path: &std::path::Path) -> bool {
        self.checks_metadata(path)
            || self.text.applies(path)
            || self
                .custom
                .is_some_and(|cfg| cfg.matching_regex(path).next().is_some())
    }

    fn checks_metadata(&self, path: &std::path::Path) -> bool {
        self.metadata
            .as_ref()
            .is_some_and(|scanner| scanner.applies(path))
    }

    fn checks_javascript(&self, path: &std::path::Path) -> bool {
        self.lwc.applies(path) || self.aura.applies(path)
    }

    /// Lint Apex, Flow, Lightning JavaScript, LWC TypeScript or project text according to its path.
    pub fn lint(&self, path: &str, src: &str) -> Vec<Diagnostic> {
        let out = if flow::is_flow_path(path) {
            self.lint_flow(path, src)
        } else if self.lwc.applies(path.as_ref())
            || self
                .metadata
                .as_ref()
                .is_some_and(|s| s.checks_lwc(path.as_ref()))
        {
            self.lwc
                .scan(path, src, &self.options, self.metadata.as_deref())
        } else if let Some(scanner) = self.metadata.as_ref().filter(|s| s.applies(path.as_ref())) {
            let mut out = Vec::new();
            if let Ok(doc) = roxmltree::Document::parse(src) {
                scanner.scan(path, &doc, &mut out);
            }
            out
        } else if self.aura.applies(path.as_ref()) {
            self.aura.scan(path, src)
        } else if is_apex_path(path.as_ref()) && self.has_apex_rules() {
            parse(src).map_or_else(Vec::new, |tree| self.lint_tree(path, src, &tree))
        } else {
            Vec::new()
        };
        self.finish(path, src, out)
    }

    /// Lint the same parsed source used for the project index.
    pub fn lint_parsed(&self, path: &str, file: &ApexFile) -> Vec<Diagnostic> {
        let out = if self.has_apex_rules() {
            self.lint_tree(path, &file.src, &file.tree)
        } else {
            Vec::new()
        };
        self.finish(path, &file.src, out)
    }

    fn finish(&self, path: &str, src: &str, mut out: Vec<Diagnostic>) -> Vec<Diagnostic> {
        self.text.scan(path, src, self.custom, &mut out);
        if !self.options.severity.is_empty() {
            for d in &mut out {
                if let Some(level) = self.options.severity.get(d.rule.as_ref()) {
                    d.severity = *level;
                }
            }
        }
        out
    }

    fn lint_tree(&self, path: &str, src: &str, tree: &Tree) -> Vec<Diagnostic> {
        let mut ctx = Ctx::new(src, path, &self.options);
        let mut hierarchy = project::Project::default();
        ctx.project = self.project.as_deref();
        let local = self.project.is_none();
        if local && self.rules.iter().any(|r| r.meta().code == "AL417") {
            hierarchy.hierarchy(tree.root_node(), &ctx);
            hierarchy.finish();
            ctx.project = Some(&hierarchy);
        }
        let methods = local && self.rules.iter().any(|r| r.meta().code == "AL310");
        let mut refs = if methods {
            project::References::local(tree.root_node())
        } else {
            project::References::default()
        };
        let mut calls = project::Project::default();
        let mut pending = Vec::new();
        let mut matches = Vec::new();
        visit(tree.root_node(), &mut |n| {
            if methods {
                refs.record(n, &ctx, &mut calls);
            }
            if let Some(queries) = self.xpath.get(n.kind_id() as usize) {
                xpath::check(n, &ctx, queries, &mut matches);
            }
            if let Some(idx) = self.dispatch.get(n.kind_id() as usize) {
                for &i in idx {
                    let rule = self.rules[i];
                    if methods && rule.meta().code == "AL310" {
                        pending.push((rule, n));
                        continue;
                    }
                    ctx.rule = Some(rule.meta());
                    rule.check(n, &mut ctx);
                }
            }
        });
        // A later method or sibling class may call an earlier declaration.
        if methods {
            calls.resolve();
        }
        ctx.project = Some(&calls);
        for (rule, n) in pending {
            ctx.rule = Some(rule.meta());
            rule.check(n, &mut ctx);
        }
        if ctx.findings.is_empty() && matches.is_empty() {
            return Vec::new();
        }
        let comments = suppress::Comments::new(src);
        let columns = Columns::new(src);
        let mut out: Vec<Diagnostic> = ctx
            .findings
            .into_iter()
            .filter(|f| !comments.suppresses(f.position.row + 1, f.meta))
            .map(|f| Diagnostic {
                path: path.to_string(),
                line: f.position.row + 1,
                column: columns.get(f.position) + 1,
                code: f.meta.code.into(),
                rule: f.meta.name.into(),
                category: f.meta.category.as_str(),
                severity: f.meta.severity,
                message: f.message,
            })
            .collect();
        for (position, rule, message) in matches {
            let line = position.row + 1;
            if !comments.suppresses_rule(line, &rule.name, &rule.name) {
                out.push(Diagnostic {
                    path: path.to_owned(),
                    line,
                    column: columns.get(position) + 1,
                    code: rule.name.clone().into(),
                    rule: rule.name.clone().into(),
                    category: rule.category(),
                    severity: rule.severity,
                    message,
                });
            }
        }
        out.sort_by(|a, b| (a.line, a.column, &a.code).cmp(&(b.line, b.column, &b.code)));
        out
    }
}

impl Linter<'_> {
    fn lint_flow(&self, path: &str, src: &str) -> Vec<Diagnostic> {
        let flow_rules = self.has_flow_rules();
        let scanner = self.metadata.as_ref().filter(|s| s.applies(path.as_ref()));
        if !flow_rules && scanner.is_none() {
            return Vec::new();
        }
        let Some(parsed) = flow::Flow::parse(src) else {
            return Vec::new();
        };
        let mut out = if flow_rules && parsed.is_scannable() {
            self.flow_findings(path, &parsed)
        } else {
            Vec::new()
        };
        if let Some(scanner) = scanner {
            scanner.scan(path, &parsed.doc, &mut out);
        }
        out.sort_by(|a, b| (a.line, a.column, &a.code).cmp(&(b.line, b.column, &b.code)));
        out
    }

    fn flow_findings(&self, path: &str, parsed: &flow::Flow<'_>) -> Vec<Diagnostic> {
        let mut ctx = flow::FlowCtx::new(parsed, &self.options, self.rules[0].meta());
        if let Some(s) = &self.subflows {
            ctx.cycles = s.cycles(path);
        }
        if let Some(d) = &self.dataflow {
            ctx.dataflow = Some((d, path));
        }
        for rule in self.rules.iter().filter(|r| r.meta().is_flow()) {
            ctx.rule = rule.meta();
            rule.check_flow(&mut ctx);
        }
        ctx.findings
            .into_iter()
            .map(|f| Diagnostic {
                path: path.to_string(),
                line: f.line,
                column: f.column,
                code: f.meta.code.into(),
                rule: f.meta.name.into(),
                category: f.meta.category.as_str(),
                severity: f.meta.severity,
                message: f.message,
            })
            .collect()
    }
}

/// Lint one Apex source file with the given rules. Prefer [`Linter`] when
/// linting many files, so the rule dispatch table is built once.
pub fn lint_source(path: &str, src: &str, rules: &[&dyn Rule]) -> Vec<Diagnostic> {
    Linter::new(rules.to_vec()).lint(path, src)
}

/// Converts tree-sitter's byte columns to character (code point) columns.
struct Columns<'a> {
    src: &'a str,
    /// Byte offset of each line start; empty for ASCII sources, where bytes
    /// and characters agree.
    line_starts: Vec<usize>,
}

impl<'a> Columns<'a> {
    fn new(src: &'a str) -> Self {
        let line_starts = if src.is_ascii() {
            vec![]
        } else {
            std::iter::once(0)
                .chain(src.match_indices('\n').map(|(i, _)| i + 1))
                .collect()
        };
        Columns { src, line_starts }
    }

    /// 0-based character column of `p`.
    fn get(&self, p: tree_sitter::Point) -> usize {
        let Some(&start) = self.line_starts.get(p.row) else {
            return p.column;
        };
        self.src
            .get(start..start + p.column)
            .map_or(p.column, |s| s.chars().count())
    }
}

/// Iterative pre-order traversal (avoids stack overflow on deeply nested code).
fn visit<'t>(root: Node<'t>, f: &mut impl FnMut(Node<'t>)) {
    let mut cursor = root.walk();
    loop {
        f(cursor.node());
        if cursor.goto_first_child() {
            continue;
        }
        loop {
            if cursor.goto_next_sibling() {
                break;
            }
            if !cursor.goto_parent() {
                return;
            }
        }
    }
}
