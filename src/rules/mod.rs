//! Lint rules, grouped by PMD category (`bestpractices`, `codestyle`, `design`,
//! `errorprone`, `performance`, `security`). Every rule has the same name as the
//! PMD Apex rule it mirrors, so results can be checked for parity against PMD.
//!
//! Codes encode the category: `AL1xx` best practices, `AL2xx` code style,
//! `AL3xx` design, `AL4xx` error prone, `AL5xx` performance, `AL6xx` security.
//!
//! To add a rule: create `src/rules/<category>/<rule_name>.rs`, implement [`Rule`],
//! register it in that category's `rules()`, and add a fixture under
//! `tests/fixtures/rules/` with `// expect: ALxxx` markers.

use crate::diagnostic::Severity;
use std::fmt;
use tree_sitter::Node;

pub mod helpers;
pub mod options;

mod bestpractices;
mod codestyle;
mod design;
mod errorprone;
mod performance;
mod security;

/// Everything a rule file needs.
pub(crate) mod prelude {
    pub use super::helpers::*;
    pub use super::{Category, Ctx, Meta, Rule};
    pub use crate::diagnostic::Severity;
    pub use tree_sitter::Node;
}

/// PMD rule category. The PMD rule reference is `category/apex/<category>.xml/<Name>`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Category {
    BestPractices,
    CodeStyle,
    Design,
    ErrorProne,
    Performance,
    Security,
}

impl Category {
    pub const ALL: [Category; 6] = [
        Category::BestPractices,
        Category::CodeStyle,
        Category::Design,
        Category::ErrorProne,
        Category::Performance,
        Category::Security,
    ];

    /// PMD's name for the category (also its ruleset file name).
    pub fn as_str(self) -> &'static str {
        match self {
            Category::BestPractices => "bestpractices",
            Category::CodeStyle => "codestyle",
            Category::Design => "design",
            Category::ErrorProne => "errorprone",
            Category::Performance => "performance",
            Category::Security => "security",
        }
    }
}

impl fmt::Display for Category {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

/// Static description of a rule.
#[derive(Debug)]
pub struct Meta {
    /// Stable short code, e.g. `AL401`.
    pub code: &'static str,
    /// Rule name; identical to the PMD rule name.
    pub name: &'static str,
    pub category: Category,
    pub severity: Severity,
    pub description: &'static str,
    /// tree-sitter node kinds this rule wants to see. `check` is only called
    /// for nodes of these kinds, so a rule costs nothing on other nodes.
    pub kinds: &'static [&'static str],
}

impl Meta {
    /// The PMD rule reference, usable in a PMD ruleset XML file.
    pub fn pmd_ref(&self) -> String {
        format!("category/apex/{}.xml/{}", self.category, self.name)
    }
}

pub trait Rule: Sync + Send {
    fn meta(&self) -> &'static Meta;
    /// Called for every node whose kind is listed in `meta().kinds`,
    /// during a single traversal of the tree shared by all rules.
    fn check<'t>(&self, node: Node<'t>, ctx: &mut Ctx<'_, 't>);
}

/// A finding produced by a rule, before it is tied to a file path.
pub struct Finding {
    pub position: tree_sitter::Point,
    pub meta: &'static Meta,
    pub message: String,
}

/// ASCII case-insensitive substring search.
fn contains_ci(haystack: &str, needle: &str) -> bool {
    let (h, n) = (haystack.as_bytes(), needle.as_bytes());
    let first = n[0].to_ascii_lowercase();
    (0..h.len().saturating_sub(n.len() - 1))
        .any(|i| h[i].to_ascii_lowercase() == first && h[i..i + n.len()].eq_ignore_ascii_case(n))
}

/// Per-file state handed to rules.
pub struct Ctx<'a, 't> {
    pub src: &'a str,
    pub options: &'a options::Options,
    pub(crate) rule: &'static Meta,
    pub(crate) findings: Vec<Finding>,
    /// False if the source never mentions `SuppressWarnings`, so reports can
    /// skip the walk up the tree (`Node::parent` is slow in wide classes).
    may_suppress: bool,
    /// Per-file state of `ApexCRUDViolation`, the one rule that needs state
    /// across nodes (it holds nodes, hence the tree lifetime `'t`).
    pub(crate) crud: Option<Box<security::CrudState<'t>>>,
}

impl<'a> Ctx<'a, '_> {
    pub(crate) fn new(src: &'a str, options: &'a options::Options, rule: &'static Meta) -> Self {
        Ctx {
            src,
            options,
            rule,
            findings: Vec::new(),
            may_suppress: contains_ci(src, "SuppressWarnings"),
            crud: None,
        }
    }

    /// Source text of a node.
    pub fn text(&self, n: Node) -> &'a str {
        &self.src[n.byte_range()]
    }

    /// Report a finding for the current rule at `n`, unless an enclosing
    /// `@SuppressWarnings` annotation suppresses it.
    pub fn report(&mut self, n: Node, message: impl Into<String>) {
        if self.may_suppress && crate::suppress::by_annotation(n, self.rule, self) {
            return;
        }
        self.findings.push(Finding {
            position: n.start_position(),
            meta: self.rule,
            message: message.into(),
        });
    }
}

/// Every rule, in code order.
pub fn all() -> Vec<&'static dyn Rule> {
    let mut v = Vec::new();
    v.extend(bestpractices::rules());
    v.extend(codestyle::rules());
    v.extend(design::rules());
    v.extend(errorprone::rules());
    v.extend(performance::rules());
    v.extend(security::rules());
    v.sort_by_key(|r| r.meta().code);
    v
}

/// True if `selector` picks `meta`. A selector is a rule code (`AL401`), a code
/// prefix (`AL4`), a rule name (`EmptyCatchBlock`), a category (`security`) or `ALL`.
pub fn matches(meta: &Meta, selector: &str) -> bool {
    let s = selector.trim();
    s.eq_ignore_ascii_case("all")
        || s.eq_ignore_ascii_case(meta.name)
        || s.eq_ignore_ascii_case(meta.category.as_str())
        || (s.len() >= 2
            && s[..2].eq_ignore_ascii_case("AL")
            && meta
                .code
                .get(..s.len())
                .is_some_and(|p| p.eq_ignore_ascii_case(s)))
}
