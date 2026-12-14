//! aplint: a fast Salesforce Apex linter written in Rust.
//!
//! ```
//! use aplint::{Linter, rules};
//!
//! let linter = Linter::new(rules::all());
//! let diags = linter.lint("Foo.cls", "public class Foo { void m() { try { x(); } catch (Exception e) { } } }");
//! assert!(diags.iter().any(|d| d.rule == "EmptyCatchBlock"));
//! ```

pub mod config;
pub mod diagnostic;
pub mod manifest;
pub mod rules;
pub mod sarif;
mod suppress;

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

/// A set of rules, prepared for linting many files. Cheap to share across threads.
pub struct Linter<'r> {
    rules: Vec<&'r dyn Rule>,
    options: Options,
    /// Indexed by node kind id: indexes into `rules` of the rules that want that kind.
    dispatch: Vec<Vec<usize>>,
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
            rules,
            options,
            dispatch,
        }
    }

    pub fn rules(&self) -> &[&'r dyn Rule] {
        &self.rules
    }

    /// Lint one Apex source file. `path` is only used to label diagnostics.
    pub fn lint(&self, path: &str, src: &str) -> Vec<Diagnostic> {
        if self.rules.is_empty() {
            return Vec::new();
        }
        let Some(tree) = parse(src) else {
            return Vec::new();
        };
        let mut ctx = Ctx::new(src, &self.options, self.rules[0].meta());
        visit(tree.root_node(), &mut |n| {
            if let Some(idx) = self.dispatch.get(n.kind_id() as usize) {
                for &i in idx {
                    let rule = self.rules[i];
                    ctx.rule = rule.meta();
                    rule.check(n, &mut ctx);
                }
            }
        });
        if ctx.findings.is_empty() {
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
                code: f.meta.code,
                rule: f.meta.name,
                category: f.meta.category.as_str(),
                severity: f.meta.severity,
                message: f.message,
            })
            .collect();
        out.sort_by(|a, b| (a.line, a.column, a.code).cmp(&(b.line, b.column, b.code)));
        out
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
