//! One-way config migration. Never resolve external references or load plugins.
use crate::{
    config::Config,
    rules::{self, Category, Meta, options::Options},
};
use anyhow::{Context, Result, bail, ensure};
use serde::Serialize;
use std::{
    collections::{BTreeMap, BTreeSet},
    io::Write,
    path::Path,
};

mod analyzer;

#[derive(Default, Serialize)]
struct Migration {
    #[serde(skip_serializing_if = "BTreeSet::is_empty")]
    select: BTreeSet<String>,
    #[serde(skip_serializing_if = "BTreeSet::is_empty")]
    ignore: BTreeSet<String>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    exclude: Vec<String>,
    #[serde(
        rename = "per-file-ignores",
        skip_serializing_if = "BTreeMap::is_empty"
    )]
    per_file: BTreeMap<String, BTreeSet<String>>,
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    rules: BTreeMap<String, toml::Table>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    regex: Vec<toml::Table>,
    #[serde(skip)]
    warnings: BTreeSet<String>,
}

pub(crate) fn run(input: &Path, output: Option<&Path>) -> Result<()> {
    let source = std::fs::read_to_string(input)
        .with_context(|| format!("cannot read {}", input.display()))?;
    let mut migration = Migration::default();
    let ext = input
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or_default()
        .to_ascii_lowercase();
    let result = match ext.as_str() {
        "xml" => migration.pmd(source.trim_start_matches('\u{feff}')),
        "yaml" | "yml" => migration.analyzer(&source),
        _ => bail!("expected a PMD .xml or Code Analyzer .yml or .yaml file"),
    };
    for message in &migration.warnings {
        writeln!(std::io::stderr(), "aplint: {message}")?;
    }
    result.with_context(|| format!("cannot migrate {}", input.display()))?;
    let text = toml::to_string_pretty(&migration)?;
    ensure!(
        !text.trim().is_empty(),
        "no supported configuration settings to migrate"
    );
    Config::parse(&text, Path::new(".")).context("invalid migrated configuration")?;
    if let Some(file) = output {
        let mut writer = std::fs::File::create_new(file).with_context(|| {
            format!(
                "cannot create {} (output must be a new file)",
                file.display()
            )
        })?;
        writer.write_all(text.as_bytes())?;
    } else {
        std::io::stdout().lock().write_all(text.as_bytes())?;
    }
    Ok(())
}

fn severity(value: &str) -> Option<&'static str> {
    match value.trim().to_ascii_lowercase().as_str() {
        "1" | "2" | "critical" | "high" => Some("error"),
        "3" | "moderate" => Some("warning"),
        "4" | "5" | "low" | "info" => Some("info"),
        _ => None,
    }
}

impl Migration {
    fn skip(&mut self, setting: impl std::fmt::Display) {
        self.warnings
            .insert(format!("skipped unsupported {setting}"));
    }

    fn set_level(&mut self, name: &str, value: &str) {
        if let Some(level) = severity(value) {
            self.rules
                .entry(name.into())
                .or_default()
                .insert("severity".into(), level.into());
        } else {
            self.skip(format!("severity for {name}"));
        }
    }

    fn pmd(&mut self, source: &str) -> Result<()> {
        let doc = roxmltree::Document::parse(source)?;
        let root = doc.root_element();
        ensure!(
            root.tag_name().name() == "ruleset",
            "expected a PMD ruleset"
        );
        let all = rules::all();
        for node in root.children().filter(|n| n.is_element()) {
            match node.tag_name().name() {
                "description" => continue,
                "rule" => {}
                other => {
                    self.skip(format!("PMD {other}"));
                    continue;
                }
            }
            let Some(reference) = node.attribute("ref") else {
                // Include the location so duplicate names survive warning deduplication.
                let position = doc.text_pos_at(node.range().start);
                let name = node.attribute("name").unwrap_or("<unnamed>");
                let class = node.attribute("class").unwrap_or("<missing>");
                let language = node.attribute("language").unwrap_or("unspecified");
                let kind = match class {
                    "net.sourceforge.pmd.lang.rule.xpath.XPathRule"
                    | "net.sourceforge.pmd.lang.rule.XPathRule"
                    | "net.sourceforge.pmd.lang.apex.rule.ApexXPathRule" => "XPath",
                    _ => "inline",
                };
                self.skip(format!(
                    "PMD {kind} rule {name:?} ({class:?}, language {language:?}) at {position}. Keep this check in PMD."
                ));
                continue;
            };
            let matches: Vec<_> = all
                .iter()
                .map(|r| r.meta())
                .filter(|m| {
                    let path = if m.category == Category::AppExchange {
                        format!("sfca/rulesets/AppExchange_apex.xml/{}", m.name)
                    } else if let Some(path) = m.pmd_ref() {
                        path
                    } else {
                        return false;
                    };
                    path == reference
                        || path
                            .rsplit_once('/')
                            .is_some_and(|(category, _)| category == reference)
                })
                .collect();
            if matches.is_empty() {
                self.skip(format!("PMD rule {reference:?}"));
                continue;
            }
            for attr in node.attributes().filter(|a| a.name() != "ref") {
                self.skip(format!("{reference} attribute {}", attr.name()));
            }
            let mut excluded = BTreeSet::new();
            for child in node.children().filter(|n| n.is_element()) {
                match child.tag_name().name() {
                    "exclude" => {
                        let name = child.attribute("name").unwrap_or("");
                        if matches.iter().any(|m| m.name == name) {
                            excluded.insert(name);
                        } else {
                            self.skip(format!("exclusion {name} in {reference}"));
                        }
                    }
                    "priority" => {
                        for m in &matches {
                            self.set_level(m.name, child.text().unwrap_or(""));
                        }
                    }
                    "properties" => {
                        for property in child.children().filter(|n| n.is_element()) {
                            for m in &matches {
                                self.property(m, property);
                            }
                        }
                    }
                    other => self.skip(format!("{reference} {other}")),
                }
            }
            self.select.extend(
                matches
                    .iter()
                    .filter(|m| !excluded.contains(m.name))
                    .map(|m| m.name.to_owned()),
            );
        }
        ensure!(!self.select.is_empty(), "no supported Apex rules selected");
        self.rules.retain(|name, _| self.select.contains(name));
        Ok(())
    }

    fn property(&mut self, meta: &Meta, node: roxmltree::Node<'_, '_>) {
        let key = node.attribute("name").unwrap_or("");
        let value = node
            .attribute("value")
            .or_else(|| {
                node.children()
                    .find(|n| n.tag_name().name() == "value")
                    .and_then(|n| n.text())
            })
            .unwrap_or("");
        // Let the existing rule option deserializer decide the type, including numeric-looking patterns.
        for candidate in [
            Some(toml::Value::String(value.into())),
            value.parse::<i64>().ok().map(Into::into),
            value.parse::<bool>().ok().map(Into::into),
        ]
        .into_iter()
        .flatten()
        {
            let mut option = toml::Table::new();
            option.insert(key.into(), candidate.clone());
            if Options::default().set(meta.name, option).is_ok() {
                self.rules
                    .entry(meta.name.into())
                    .or_default()
                    .insert(key.into(), candidate);
                return;
            }
        }
        self.skip(format!("PMD property {}.{key}", meta.name));
    }
}
