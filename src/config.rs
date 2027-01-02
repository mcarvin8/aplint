//! `aplint.toml`: rule selection, excluded files, per-file ignores and rule
//! options.
//!
//! ```toml
//! select = ["ALL"]
//! ignore = ["AL207"]
//! exclude = ["force-app/legacy"]
//!
//! [per-file-ignores]
//! "*_Test.cls" = ["AL108"]
//!
//! [rules.CyclomaticComplexity]
//! methodReportLevel = 15
//! ```
//!
//! Patterns are globs relative to the directory holding the config file.
//! A pattern without `/` matches a file or directory name anywhere; one with
//! `/` matches a path from that directory. A matching directory covers
//! everything under it.

use crate::diagnostic::Severity;
use crate::rules::{self, options::Options};
use anyhow::{Context, Result, bail};
use globset::{GlobBuilder, GlobSet, GlobSetBuilder};
use serde::Deserialize;
use std::borrow::Cow;
use std::collections::BTreeMap;
use std::path::{Component, Path, PathBuf};

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RegexSpec {
    name: String,
    pattern: String,
    files: Vec<String>,
    message: String,
    severity: Option<Severity>,
}

#[derive(Deserialize, serde::Serialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct XPathSpec {
    pub name: String,
    pub expression: String,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub properties: BTreeMap<String, crate::xpath::Property>,
    pub message: String,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub pmd_message: bool,
    pub severity: Option<Severity>,
}

impl XPathSpec {
    pub(crate) fn compile(
        &self,
        all: &[&dyn rules::Rule],
        custom: &[CustomRule],
    ) -> Result<crate::xpath::Query> {
        let name = &self.name;
        validate_name(name, "xpath", all, custom)?;
        if self.message.trim().is_empty() || self.message.chars().any(char::is_control) {
            bail!("xpath rule '{name}' requires a nonempty single-line message");
        }
        crate::xpath::Query::compile(
            &self.expression,
            &self.properties,
            self.pmd_message.then_some(self.message.as_str()),
        )
        .with_context(|| format!("invalid XPath for {name}"))
    }
}

/// Backwards-compatible name for a configured rule.
pub type RegexRule = CustomRule;

#[derive(Debug, Clone)]
pub(crate) enum Matcher {
    Text(regex::Regex, Patterns),
    XPath(crate::xpath::Query),
}

/// A configured workspace rule. Its name is also its diagnostic ID.
#[derive(Debug, Clone)]
pub struct CustomRule {
    pub name: String,
    pub message: String,
    pub severity: Severity,
    pub(crate) matcher: Matcher,
}

impl CustomRule {
    pub fn category(&self) -> &'static str {
        match self.matcher {
            Matcher::Text(..) => "regex",
            Matcher::XPath(_) => "xpath",
        }
    }

    fn matches(&self, selector: &str) -> bool {
        ["all", self.category(), &self.name]
            .iter()
            .any(|s| s.eq_ignore_ascii_case(selector.trim()))
    }
}

fn validate_name(
    name: &str,
    kind: &str,
    all: &[&dyn rules::Rule],
    custom: &[CustomRule],
) -> Result<()> {
    if !name.starts_with(|c: char| c.is_ascii_alphabetic())
        || !name
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '_' | '-'))
        || name.to_ascii_uppercase().starts_with("AL")
            && name.as_bytes().get(2).is_some_and(u8::is_ascii_digit)
        || name.eq_ignore_ascii_case("xpath")
        || all.iter().any(|r| rules::matches(r.meta(), name))
        || custom.iter().any(|r| r.matches(name))
    {
        bail!("invalid or reserved {kind} rule name '{name}' (use a unique identifier)");
    }
    Ok(())
}

fn compile_regex(specs: Vec<RegexSpec>, all: &[&dyn rules::Rule]) -> Result<Vec<CustomRule>> {
    let mut custom: Vec<CustomRule> = vec![];
    for spec in specs {
        let name = spec.name;
        validate_name(&name, "regex", all, &custom)?;
        if spec.message.trim().is_empty()
            || spec.message.chars().any(char::is_control)
            || spec.pattern.is_empty()
            || spec.files.is_empty()
            || spec.files.iter().any(|s| s.trim().is_empty())
        {
            bail!(
                "regex rule '{name}' requires a nonempty single-line message, pattern and file globs"
            );
        }
        let pattern = regex::Regex::new(&spec.pattern)
            .with_context(|| format!("invalid regex pattern for {name}"))?;
        let files =
            Patterns::new(&spec.files).with_context(|| format!("invalid files for {name}"))?;
        custom.push(CustomRule {
            name,
            matcher: Matcher::Text(pattern, files),
            message: spec.message,
            severity: spec.severity.unwrap_or(Severity::Warning),
        });
    }
    Ok(custom)
}

/// Config file names, in the order they are looked for in each directory.
pub const FILE_NAMES: &[&str] = &["aplint.toml", ".aplint.toml"];

#[derive(Deserialize, Default)]
#[serde(default, deny_unknown_fields, rename_all = "kebab-case")]
struct MetadataSettings {
    complete_apex_classes: bool,
    complete_custom_objects: bool,
    complete_custom_fields: bool,
    complete_flows: bool,
    check_package_dependencies: bool,
}

#[derive(Deserialize, Default)]
#[serde(default, deny_unknown_fields, rename_all = "kebab-case")]
struct Raw {
    metadata: MetadataSettings,
    regex: Vec<RegexSpec>,
    xpath: Vec<XPathSpec>,
    select: Vec<String>,
    ignore: Vec<String>,
    exclude: Vec<String>,
    per_file_ignores: BTreeMap<String, Vec<String>>,
    rules: BTreeMap<String, toml::Table>,
}

/// Settings from an `aplint.toml`, or the defaults when there is none.
#[derive(Debug, Clone)]
pub struct Config {
    pub(crate) source_hash: [u8; 32],
    /// The config file, if one was loaded.
    pub path: Option<PathBuf>,
    /// The directory patterns are relative to.
    pub root: PathBuf,
    /// Rule selectors to run. An empty list uses the default selection.
    pub select: Vec<String>,
    /// Rule selectors to skip.
    pub ignore: Vec<String>,
    /// Rule options.
    pub options: Options,
    /// Assert a complete inventory of local Apex classes for metadata checks.
    pub complete_apex_classes: bool,
    /// Assert a complete inventory of local custom objects.
    pub complete_custom_objects: bool,
    /// Assert a complete inventory of decomposed custom fields.
    pub complete_custom_fields: bool,
    /// Assert a complete inventory of local subflow targets.
    pub complete_flows: bool,
    /// Check visibility of references between named local packages.
    pub check_package_dependencies: bool,
    exclude: Patterns,
    pub(crate) custom: Vec<CustomRule>,
    per_file_ignores: Vec<(Patterns, Vec<Cow<'static, str>>)>,
}

impl Config {
    /// The default selection, no excludes and PMD's rule options.
    pub fn new(root: &Path) -> Self {
        Config {
            source_hash: [0; 32],
            path: None,
            root: absolute(root),
            select: vec![],
            ignore: vec![],
            options: Options::default(),
            complete_apex_classes: false,
            complete_custom_objects: false,
            complete_custom_fields: false,
            complete_flows: false,
            check_package_dependencies: false,
            exclude: Patterns::default(),
            custom: vec![],
            per_file_ignores: vec![],
        }
    }

    /// The nearest config file in `start` or one of its ancestors.
    pub fn find(start: &Path) -> Option<PathBuf> {
        absolute(start)
            .ancestors()
            .find_map(|dir| FILE_NAMES.iter().map(|n| dir.join(n)).find(|p| p.is_file()))
    }

    /// Load the nearest config file from `start` upwards, or the defaults
    /// (relative to `start`) if there is none.
    pub fn discover(start: &Path) -> Result<Self> {
        match Self::find(start) {
            Some(p) => Self::load(&p),
            None => Ok(Self::new(start)),
        }
    }

    /// Load a config file.
    pub fn load(path: &Path) -> Result<Self> {
        let src = std::fs::read_to_string(path)
            .with_context(|| format!("cannot read {}", path.display()))?;
        let root = absolute(path)
            .parent()
            .map_or_else(|| PathBuf::from("."), Path::to_path_buf);
        let mut cfg =
            Self::parse(&src, &root).with_context(|| format!("invalid {}", path.display()))?;
        cfg.path = Some(path.to_path_buf());
        Ok(cfg)
    }

    /// Parse config text; patterns are relative to `root`.
    pub fn parse(src: &str, root: &Path) -> Result<Self> {
        let raw: Raw = toml::from_str(src)?;
        let all = rules::all();
        let mut custom = compile_regex(raw.regex, &all)?;
        for spec in raw.xpath {
            let query = spec.compile(&all, &custom)?;
            custom.push(CustomRule {
                name: spec.name,
                message: spec.message,
                severity: spec.severity.unwrap_or(Severity::Warning),
                matcher: Matcher::XPath(query),
            });
        }
        let codes = |selectors: &[String]| -> Result<Vec<Cow<'static, str>>> {
            for s in selectors {
                check_selector(s, &all, &custom)?;
            }
            Ok(all
                .iter()
                .filter(|r| selectors.iter().any(|s| rules::matches(r.meta(), s)))
                .map(|r| Cow::Borrowed(r.meta().code))
                .chain(
                    custom
                        .iter()
                        .filter(|r| selectors.iter().any(|s| r.matches(s)))
                        .map(|r| Cow::Owned(r.name.clone())),
                )
                .collect())
        };
        codes(&raw.select)?;
        codes(&raw.ignore)?;
        let mut options = Options::default();
        for (key, mut table) in raw.rules {
            let Some(rule) = all.iter().find(|r| {
                key.eq_ignore_ascii_case(r.meta().name)
                    || key.eq_ignore_ascii_case(r.meta().code)
                    || r.meta()
                        .aliases()
                        .iter()
                        .any(|alias| key.eq_ignore_ascii_case(alias))
            }) else {
                bail!("[rules.{key}]: unknown rule (use a rule name or code)");
            };
            let name = rule.meta().name;
            if let Some(value) = table.remove("severity") {
                let level = value.try_into::<Severity>().map_err(|_| {
                    anyhow::anyhow!("[rules.{key}]: severity must be error, warning or info")
                })?;
                if options.severity.insert(name.to_owned(), level).is_some() {
                    return Err(anyhow::anyhow!(
                        "[rules.{key}]: duplicate severity for {name}"
                    ));
                }
                if table.is_empty() {
                    continue;
                }
            }
            options
                .set(name, table)
                .map_err(|e| anyhow::anyhow!("[rules.{key}]: {e}"))?;
        }
        let mut per_file_ignores = vec![];
        for (pattern, selectors) in &raw.per_file_ignores {
            let codes =
                codes(selectors).with_context(|| format!("per-file-ignores \"{pattern}\""))?;
            per_file_ignores.push((Patterns::new(std::slice::from_ref(pattern))?, codes));
        }
        use sha2::Digest;
        Ok(Config {
            source_hash: sha2::Sha256::digest(src).into(),
            path: None,
            root: absolute(root),
            select: raw.select,
            ignore: raw.ignore,
            options,
            complete_apex_classes: raw.metadata.complete_apex_classes,
            complete_custom_objects: raw.metadata.complete_custom_objects,
            complete_custom_fields: raw.metadata.complete_custom_fields,
            complete_flows: raw.metadata.complete_flows,
            check_package_dependencies: raw.metadata.check_package_dependencies,
            exclude: Patterns::new(&raw.exclude)?,
            custom,
            per_file_ignores,
        })
    }

    /// Resolve built-in rule selectors against this configuration. A nonempty `select`
    /// replaces the configured selection. Both ignore lists apply.
    pub fn selected_rules(
        &self,
        select: &[String],
        ignore: &[String],
    ) -> Result<Vec<&'static dyn rules::Rule>> {
        Ok(self.scan_rules(select, ignore)?.0)
    }

    /// Return the active checks and whether missing inventory settings disabled the entire selection.
    pub(crate) fn scan_rules(
        &self,
        select: &[String],
        ignore: &[String],
    ) -> Result<(Vec<&'static dyn rules::Rule>, bool)> {
        let mut rules = self.rule_inventory(select, ignore)?;
        let had_rules = !rules.is_empty();
        rules.retain(|r| {
            r.meta().category != rules::Category::Metadata
                || rules::metadata::enabled(self, r.meta().code)
        });
        let inactive = had_rules && rules.is_empty();
        Ok((rules, inactive))
    }

    /// Catalog queries can list rules even when the checkout cannot run them.
    pub(crate) fn rule_inventory(
        &self,
        select: &[String],
        ignore: &[String],
    ) -> Result<Vec<&'static dyn rules::Rule>> {
        let all = rules::all();
        let select = if select.is_empty() {
            &self.select
        } else {
            select
        };
        let ignore: Vec<_> = self.ignore.iter().chain(ignore).collect();
        for selector in select.iter().chain(ignore.iter().copied()) {
            check_selector(selector, &all, &self.custom)?;
        }
        Ok(all
            .into_iter()
            .filter(|r| {
                if select.is_empty() {
                    !matches!(
                        r.meta().category,
                        rules::Category::Locker | rules::Category::Graph
                    )
                } else {
                    select.iter().any(|s| rules::matches(r.meta(), s))
                }
            })
            .filter(|r| !ignore.iter().any(|s| rules::matches(r.meta(), s)))
            .collect())
    }

    /// True if `path` (a file or directory) is excluded.
    pub fn is_excluded(&self, path: &Path) -> bool {
        !self.exclude.is_empty() && self.exclude.matches(&self.relative(path))
    }

    pub(crate) fn select_custom(&mut self, select: &[String], ignore: &[String]) {
        let select = if select.is_empty() {
            &self.select
        } else {
            select
        };
        self.custom.retain(|r| {
            (select.is_empty() || select.iter().any(|s| r.matches(s)))
                && !self.ignore.iter().chain(ignore).any(|s| r.matches(s))
        });
    }

    pub(crate) fn matching_regex(
        &self,
        path: &Path,
    ) -> impl Iterator<Item = (&CustomRule, &regex::Regex)> {
        let rel = self.relative(path);
        self.custom.iter().filter_map(move |r| match &r.matcher {
            Matcher::Text(pattern, files) if files.matches(&rel) => Some((r, pattern)),
            _ => None,
        })
    }

    /// Codes of the rules whose findings are ignored in `path`.
    pub fn ignored_codes(&self, path: &Path) -> Vec<Cow<'static, str>> {
        if self.per_file_ignores.is_empty() {
            return vec![];
        }
        let rel = self.relative(path);
        self.per_file_ignores
            .iter()
            .filter(|(p, _)| p.matches(&rel))
            .flat_map(|(_, codes)| codes.iter().cloned())
            .collect()
    }

    /// `path` relative to the config root, with `/` separators. Paths outside
    /// the root keep their absolute form.
    fn relative(&self, path: &Path) -> Vec<String> {
        let abs = absolute(path);
        let rel = abs.strip_prefix(&self.root).unwrap_or(&abs);
        rel.components()
            .filter_map(|c| match c {
                Component::Normal(s) => Some(s.to_string_lossy().into_owned()),
                _ => None,
            })
            .collect()
    }
}

fn check_selector(s: &str, all: &[&dyn rules::Rule], custom: &[CustomRule]) -> Result<()> {
    if !all.iter().any(|r| rules::matches(r.meta(), s)) && !custom.iter().any(|r| r.matches(s)) {
        bail!("unknown rule selector '{s}' (run `aplint rules` to list rules)");
    }
    Ok(())
}

fn absolute(p: &Path) -> PathBuf {
    std::path::absolute(p).unwrap_or_else(|_| p.to_path_buf())
}

/// Globs, split into those matching a name and those matching a path.
#[derive(Debug, Clone, Default)]
pub(crate) struct Patterns {
    names: Option<GlobSet>,
    paths: Option<GlobSet>,
}

impl Patterns {
    fn new(patterns: &[String]) -> Result<Self> {
        let mut names = GlobSetBuilder::new();
        let mut paths = GlobSetBuilder::new();
        let (mut has_names, mut has_paths) = (false, false);
        for p in patterns {
            let p = p.trim_start_matches("./").trim_end_matches('/');
            let glob = GlobBuilder::new(p)
                .literal_separator(true)
                .build()
                .with_context(|| format!("invalid pattern \"{p}\""))?;
            if p.contains('/') {
                paths.add(glob);
                has_paths = true;
            } else {
                names.add(glob);
                has_names = true;
            }
        }
        Ok(Patterns {
            names: has_names.then(|| names.build()).transpose()?,
            paths: has_paths.then(|| paths.build()).transpose()?,
        })
    }

    fn is_empty(&self) -> bool {
        self.names.is_none() && self.paths.is_none()
    }

    /// True if the path, or a directory it is in, matches.
    fn matches(&self, components: &[String]) -> bool {
        if let Some(names) = &self.names {
            if components.iter().any(|c| names.is_match(c)) {
                return true;
            }
        }
        if let Some(paths) = &self.paths {
            let mut prefix = String::new();
            for c in components {
                if !prefix.is_empty() {
                    prefix.push('/');
                }
                prefix.push_str(c);
                if paths.is_match(&prefix) {
                    return true;
                }
            }
        }
        false
    }
}
