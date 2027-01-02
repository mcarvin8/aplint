//! Lint rules, grouped by PMD category (`bestpractices`, `codestyle`, `design`,
//! `errorprone`, `performance`, `security`). Every Apex rule has the same name
//! as the PMD Apex rule it mirrors, so results can be checked for parity against
//! PMD. Flow rules (`flow`) are named after Salesforce Code Analyzer's Flow
//! Scanner rules, with Lightning Flow Scanner's names as aliases.
//!
//! Codes encode the category: AL0xx AppExchange, `AL1xx` best practices, `AL2xx` code style,
//! `AL3xx` design, `AL4xx` error prone, `AL5xx` performance, `AL6xx` security,
//! `AL7xx` flow, `AL8xx` documentation, `AL9xx` regex, `LPxxx` LWC platform, `LWxxx` LWC,
//! `LTxxx` Salesforce Lightning, `AUxxx` Aura.
//!
//! To add a rule: create `src/rules/<category>/<rule_name>.rs`, implement [`Rule`],
//! register it in that category's `rules()`, and add a fixture under
//! `tests/fixtures/rules/` with `// expect: ALxxx` markers.

use crate::diagnostic::Severity;
use std::fmt;
use tree_sitter::Node;

pub mod helpers;
pub mod options;

mod appexchange;
pub(crate) mod aura;
mod bestpractices;
mod codestyle;
mod design;
mod documentation;
mod errorprone;
pub(crate) mod flow;
pub(crate) mod graph;
mod javascript;
pub(crate) mod lwc;
pub(crate) mod metadata;
mod performance;
pub(crate) mod regex;
mod security;

/// Everything a rule file needs.
pub(crate) mod prelude {
    pub use super::helpers::*;
    pub use super::{Category, Ctx, Meta, Rule};
    pub use crate::diagnostic::Severity;
    pub use tree_sitter::Node;
}

/// Rule category: a PMD category for Apex rules (the PMD rule reference is
/// `category/apex/<category>.xml/<Name>`), or `Flow` for flow rules.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Category {
    BestPractices,
    CodeStyle,
    Design,
    ErrorProne,
    Performance,
    Security,
    Documentation,
    Flow,
    Regex,
    Lwc,
    Aura,
    Locker,
    AppExchange,
    Metadata,
    Graph,
}

impl Category {
    pub const ALL: [Category; 15] = [
        Category::BestPractices,
        Category::CodeStyle,
        Category::Design,
        Category::ErrorProne,
        Category::Performance,
        Category::Security,
        Category::Documentation,
        Category::Flow,
        Category::Regex,
        Category::Lwc,
        Category::Aura,
        Category::Locker,
        Category::AppExchange,
        Category::Metadata,
        Category::Graph,
    ];

    /// The category's name: PMD's (also its ruleset file name), or `flow`.
    pub fn as_str(self) -> &'static str {
        match self {
            Category::BestPractices => "bestpractices",
            Category::CodeStyle => "codestyle",
            Category::Design => "design",
            Category::ErrorProne => "errorprone",
            Category::Performance => "performance",
            Category::Security => "security",
            Category::Documentation => "documentation",
            Category::Flow => "flow",
            Category::Regex => "regex",
            Category::Lwc => "lwc",
            Category::Aura => "aura",
            Category::Locker => "locker",
            Category::AppExchange => "appexchange",
            Category::Metadata => "metadata",
            Category::Graph => "graph",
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
    /// Rule name; identical to the PMD rule name (or, for flow rules, the
    /// Code Analyzer Flow Scanner rule name).
    pub name: &'static str,
    pub category: Category,
    pub severity: Severity,
    pub description: &'static str,
    /// tree-sitter node kinds this rule wants to see. `check` is only called
    /// for nodes of these kinds, so a rule costs nothing on other nodes.
    pub kinds: &'static [&'static str],
}

impl Meta {
    /// True for rules dispatched on the Apex syntax tree.
    pub fn is_apex(&self) -> bool {
        !matches!(
            self.category,
            Category::Metadata
                | Category::Flow
                | Category::Regex
                | Category::Lwc
                | Category::Aura
                | Category::Locker
        )
    }

    /// True for rules that check flows rather than Apex.
    pub fn is_flow(&self) -> bool {
        self.category == Category::Flow
    }

    /// The PMD rule reference, usable in a PMD ruleset XML file (Apex rules
    /// only).
    pub fn pmd_ref(&self) -> Option<String> {
        (self.is_apex() && !matches!(self.category, Category::AppExchange | Category::Graph))
            .then(|| format!("category/apex/{}.xml/{}", self.category, self.name))
    }

    /// Additional selectors from Lightning Flow Scanner and Lightning ESLint.
    pub fn aliases(&self) -> &'static [&'static str] {
        if self.category == Category::Lwc {
            lwc::aliases(self.code)
        } else if matches!(self.category, Category::Aura | Category::Locker) {
            aura::aliases(self.code)
        } else {
            flow::aliases(self.code)
        }
    }

    /// Documentation for the rule.
    pub fn help_url(&self) -> String {
        if self.category == Category::AppExchange {
            format!(
                "https://developer.salesforce.com/docs/platform/salesforce-code-analyzer/guide/rules-pmd-appexchange.html#{}",
                self.name.to_ascii_lowercase()
            )
        } else if matches!(
            self.category,
            Category::Graph
                | Category::Metadata
                | Category::Lwc
                | Category::Aura
                | Category::Locker
        ) {
            format!(
                "https://github.com/mcarvin8/aplint/blob/main/docs/rules.md#{}",
                self.code.to_ascii_lowercase()
            )
        } else if self.category == Category::Regex {
            "https://developer.salesforce.com/docs/platform/salesforce-code-analyzer/guide/rules-regex.html".to_string()
        } else if self.is_flow() {
            "https://developer.salesforce.com/docs/platform/salesforce-code-analyzer/guide/rules-flow.html"
                .to_string()
        } else {
            format!(
                "https://docs.pmd-code.org/latest/pmd_rules_apex_{}.html#{}",
                self.category,
                self.name.to_ascii_lowercase()
            )
        }
    }
}

pub trait Rule: Sync + Send {
    fn meta(&self) -> &'static Meta;
    /// Called for every node whose kind is listed in `meta().kinds`,
    /// during a single traversal of the tree shared by all rules.
    fn check<'t>(&self, _node: Node<'t>, _ctx: &mut Ctx<'_, 't>) {}
    /// Called once per flow file, for flow rules.
    fn check_flow(&self, _ctx: &mut crate::flow::FlowCtx) {}
}

/// A finding produced by a rule, before it is tied to a file path.
pub struct Finding {
    pub position: tree_sitter::Point,
    pub meta: &'static Meta,
    pub message: String,
}

/// ASCII case-insensitive substring search.
pub(crate) fn contains_ci(haystack: &str, needle: &str) -> bool {
    let (h, n) = (haystack.as_bytes(), needle.as_bytes());
    let first = n[0].to_ascii_lowercase();
    (0..h.len().saturating_sub(n.len() - 1))
        .any(|i| h[i].to_ascii_lowercase() == first && h[i..i + n.len()].eq_ignore_ascii_case(n))
}

/// Per-file state handed to rules.
pub struct Ctx<'a, 't> {
    pub src: &'a str,
    /// The file's path as given to [`crate::Linter::lint`].
    pub path: &'a str,
    pub options: &'a options::Options,
    pub(crate) project: Option<&'a crate::project::Project>,
    pub(crate) rule: Option<&'static Meta>,
    pub(crate) findings: Vec<Finding>,
    /// False if the source never mentions `SuppressWarnings`, so reports can
    /// skip the walk up the tree (`Node::parent` is slow in wide classes).
    pub(crate) may_suppress: bool,
    /// Per-file state of `ApexCRUDViolation`, the one rule that needs state
    /// across nodes (it holds nodes, hence the tree lifetime `'t`).
    pub(crate) crud: Option<Box<security::CrudState<'t>>>,
}

impl<'a> Ctx<'a, '_> {
    pub(crate) fn new(src: &'a str, path: &'a str, options: &'a options::Options) -> Self {
        Ctx {
            src,
            path,
            options,
            project: None,
            rule: None,
            findings: Vec::new(),
            may_suppress: contains_ci(src, "SuppressWarnings"),
            crud: None,
        }
    }

    /// The `<apiVersion>` of the file's `-meta.xml`, like PMD's
    /// `ASTApexFile::getApiVersion`; `None` if there is none or it can't be read.
    pub fn api_version(&self) -> Option<f64> {
        let xml = std::fs::read_to_string(format!("{}-meta.xml", self.path)).ok()?;
        let start = xml.find("<apiVersion>")? + "<apiVersion>".len();
        let len = xml[start..].find('<')?;
        xml[start..start + len].trim().parse().ok()
    }

    /// Source text of a node.
    pub fn text(&self, n: Node) -> &'a str {
        &self.src[n.byte_range()]
    }

    /// Report a finding for the current rule at `n`, unless an enclosing
    /// `@SuppressWarnings` annotation suppresses it.
    pub fn report(&mut self, n: Node, message: impl Into<String>) {
        let rule = self.rule.expect("report during built-in rule dispatch");
        if self.may_suppress && crate::suppress::by_annotation(n, rule.code, rule.name, self) {
            return;
        }
        self.findings.push(Finding {
            position: n.start_position(),
            meta: rule,
            message: message.into(),
        });
    }
}

/// Every rule, in code order.
pub fn all() -> Vec<&'static dyn Rule> {
    let mut v = Vec::new();
    v.extend(appexchange::rules());
    v.extend(bestpractices::rules());
    v.extend(codestyle::rules());
    v.extend(design::rules());
    v.extend(documentation::rules());
    v.extend(errorprone::rules());
    v.extend(performance::rules());
    v.extend(security::rules());
    v.extend(flow::rules());
    v.extend(regex::rules());
    v.extend(lwc::rules());
    v.extend(aura::rules());
    v.extend(metadata::rules());
    v.extend(graph::rules());
    v.sort_by_key(|r| r.meta().code);
    v
}

/// True if `selector` picks `meta`. A selector is a rule code (`AL401`), a code
/// prefix (`AL4`), a rule name (`EmptyCatchBlock`) or alias, a category
/// (`security`) or `ALL`.
pub fn matches(meta: &Meta, selector: &str) -> bool {
    let s = selector.trim();
    s.eq_ignore_ascii_case("all")
        || s.eq_ignore_ascii_case(meta.name)
        || meta.aliases().iter().any(|a| s.eq_ignore_ascii_case(a))
        || s.eq_ignore_ascii_case(meta.category.as_str())
        || (s.len() >= 2
            && meta
                .code
                .get(..s.len())
                .is_some_and(|p| p.eq_ignore_ascii_case(s)))
}
