use super::{Migration, severity};
use crate::{
    config::Config,
    rules::{self, Category},
};
use anyhow::{Context, Result, ensure};
use serde_json::Value;
use std::path::Path;

fn fields(value: &Value) -> Result<&serde_json::Map<String, Value>> {
    value.as_object().context("expected a YAML mapping")
}

fn level(value: &Value) -> String {
    value
        .as_str()
        .map(str::to_owned)
        .unwrap_or_else(|| value.to_string())
}

fn engine(cat: Category) -> &'static str {
    match cat {
        Category::Flow => "flow",
        Category::Regex => "regex",
        _ => "pmd",
    }
}

impl Migration {
    pub(super) fn analyzer(&mut self, source: &str) -> Result<()> {
        let doc: Value = serde_yaml_ng::from_str(source)?;
        let root = fields(&doc)?;
        // Register custom names before resolving overrides and suppressions.
        if let Some(engines) = root.get("engines") {
            for (id, settings) in fields(engines)? {
                if !matches!(id.as_str(), "pmd" | "flow" | "regex") {
                    self.skip(format!("engine {id}"));
                    continue;
                }
                for (key, value) in fields(settings)? {
                    match key.as_str() {
                        "disable_engine" => {
                            if value.as_bool().context("expected boolean disable_engine")? {
                                if id == "pmd" {
                                    self.ignore.extend(
                                        Category::ALL
                                            .into_iter()
                                            .filter(|c| engine(*c) == "pmd")
                                            .map(|c| c.to_string()),
                                    );
                                } else {
                                    self.ignore.insert(id.clone());
                                }
                            }
                        }
                        "custom_rules" if id == "regex" => {
                            for (name, spec) in fields(value)? {
                                if let Err(e) = self.custom(name, spec) {
                                    self.skip(format!("custom Regex rule {name} ({e})"));
                                }
                            }
                        }
                        _ => self.skip(format!("engines.{id}.{key}")),
                    }
                }
            }
        }
        for (key, value) in root {
            match key.as_str() {
                "engines" => {}
                "rules" => self.overrides(value)?,
                "ignores" => {
                    for (k, items) in fields(value)? {
                        if k == "files" {
                            for item in items.as_array().context("expected ignores.files list")? {
                                self.exclude
                                    .push(item.as_str().context("expected file glob")?.into());
                            }
                        } else {
                            self.skip(format!("ignores.{k}"));
                        }
                    }
                }
                "suppressions" => self.suppressions(value)?,
                _ if value.is_null() => {}
                _ => self.skip(key),
            }
        }
        self.warnings.insert("Code Analyzer settings are overrides. Review rule selection and globs against aplint defaults.".into());
        Ok(())
    }

    fn resolve(&self, id: &str, name: &str) -> Option<String> {
        if id == "regex" && self.regex.iter().any(|t| t["name"].as_str() == Some(name)) {
            return Some(name.into());
        }
        rules::all()
            .iter()
            .map(|r| r.meta())
            .find(|m| {
                engine(m.category) == id
                    && (m.name.eq_ignore_ascii_case(name) || m.aliases().contains(&name))
            })
            .map(|m| m.name.into())
    }

    fn overrides(&mut self, value: &Value) -> Result<()> {
        for (id, overrides) in fields(value)? {
            if !matches!(id.as_str(), "pmd" | "flow" | "regex") {
                self.skip(format!("rules.{id}"));
                continue;
            }
            for (name, settings) in fields(overrides)? {
                let Some(rule) = self.resolve(id, name) else {
                    self.skip(format!("{id}:{name}"));
                    continue;
                };
                for (key, v) in fields(settings)? {
                    match key.as_str() {
                        "disabled" => {
                            if v.as_bool().context("expected boolean disabled")? {
                                self.ignore.insert(rule.clone());
                            }
                        }
                        "severity" => {
                            let raw = level(v);
                            if let Some(custom) = self
                                .regex
                                .iter_mut()
                                .find(|t| t["name"].as_str() == Some(&rule))
                            {
                                custom.insert(
                                    "severity".into(),
                                    severity(&raw).context("unknown custom severity")?.into(),
                                );
                            } else {
                                self.set_level(&rule, &raw);
                            }
                        }
                        _ => self.skip(format!("rules.{id}.{name}.{key}")),
                    }
                }
            }
        }
        Ok(())
    }

    fn suppressions(&mut self, value: &Value) -> Result<()> {
        for (path, items) in fields(value)? {
            for item in items.as_array().context("expected suppression list")? {
                let selector = item["rule_selector"]
                    .as_str()
                    .context("expected rule_selector")?;
                let rule = selector
                    .split_once(':')
                    .and_then(|(id, name)| self.resolve(id, name));
                // A finite allowance cannot safely become an unlimited per-file ignore.
                if let (Some(rule), Some(Value::Null)) =
                    (rule, item.get("max_suppressed_violations"))
                {
                    self.per_file.entry(path.clone()).or_default().insert(rule);
                } else {
                    self.skip(format!("suppression {path} {selector}"));
                }
            }
        }
        Ok(())
    }

    fn custom(&mut self, name: &str, spec: &Value) -> Result<()> {
        for key in fields(spec)?.keys() {
            match key.as_str() {
                "regex" | "description" | "violation_message" | "severity" | "file_extensions" => {}
                "tags" => self.skip(format!("tags for {name}")),
                _ => anyhow::bail!("unsupported {key}"),
            }
        }
        let (body, flags) = spec["regex"]
            .as_str()
            .and_then(|s| s.strip_prefix('/'))
            .and_then(|s| s.rsplit_once('/'))
            .context("expected /pattern/g")?;
        ensure!(
            flags.contains('g') && flags.chars().all(|c| "gimsu".contains(c)),
            "unsupported flags"
        );
        let modes = flags.replace(['g', 'u'], "");
        let pattern = if modes.is_empty() {
            body.to_owned()
        } else {
            format!("(?{modes}){body}")
        };
        let message = spec
            .get("violation_message")
            .unwrap_or(&spec["description"])
            .as_str()
            .context("missing description")?;
        let mut files = vec![];
        if let Some(exts) = spec.get("file_extensions") {
            for ext in exts.as_array().context("expected extension list")? {
                let s = ext.as_str().context("expected extension")?;
                ensure!(
                    s.starts_with('.')
                        && s.chars()
                            .all(|c| c.is_ascii_alphanumeric() || "._-".contains(c)),
                    "invalid extension"
                );
                files.push(toml::Value::String(format!("*{s}")));
            }
        } else {
            files.push("*".into());
        }
        let mut rule = toml::Table::new();
        rule.insert("name".into(), name.into());
        rule.insert("pattern".into(), pattern.into());
        rule.insert("message".into(), message.into());
        rule.insert("files".into(), files.into());
        if let Some(v) = spec.get("severity") {
            rule.insert(
                "severity".into(),
                severity(&level(v)).context("unknown severity")?.into(),
            );
        }
        let probe = Migration {
            regex: vec![rule.clone()],
            ..Default::default()
        };
        Config::parse(&toml::to_string(&probe)?, Path::new("."))?;
        self.regex.push(rule);
        self.warnings.insert("Review converted JavaScript regexes for Rust syntax, Unicode and extension case differences.".into());
        Ok(())
    }
}
