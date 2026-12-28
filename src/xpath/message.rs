//! PMD XPath supplies one positional argument, the matched node's image.
//! Resolve rule properties once and keep their contents literal.
use super::Property;
use anyhow::{Context, Result, bail, ensure};
use std::collections::BTreeMap;

#[derive(Debug, Clone)]
pub(super) struct Message(Vec<String>);

impl Message {
    pub(super) fn compile(mut text: &str, properties: &BTreeMap<String, Property>) -> Result<Self> {
        let mut parts = Vec::new();
        let mut part = String::new();
        let mut quoted = false;
        while !text.is_empty() {
            if let Some(rest) = text.strip_prefix("''") {
                part.push('\'');
                text = rest;
            } else if let Some(rest) = text.strip_prefix('\'') {
                quoted = !quoted;
                text = rest;
            } else if let Some(rest) = text.strip_prefix("${") {
                let (name, tail) = rest
                    .split_once('}')
                    .context("unterminated message property")?;
                let property = properties
                    .get(name)
                    .with_context(|| format!("unknown message property {name}"))?;
                match property {
                    Property::Text(s) => part.push_str(s),
                    Property::Strings(values) => part.push_str(&format!("[{}]", values.join(", "))),
                    Property::Integer(n) => part.push_str(&n.to_string()),
                    Property::Boolean(b) => part.push_str(&b.to_string()),
                }
                text = tail;
            } else if !quoted && let Some(rest) = text.strip_prefix("{0}") {
                parts.push(std::mem::take(&mut part));
                text = rest;
            } else {
                let ch = text.chars().next().unwrap();
                if !quoted && matches!(ch, '{' | '}') {
                    bail!("unsupported PMD message placeholder");
                }
                part.push(ch);
                text = &text[ch.len_utf8()..];
            }
        }
        parts.push(part);
        ensure!(
            !parts.iter().any(|s| s.chars().any(char::is_control)),
            "multiline PMD message"
        );
        ensure!(
            parts.len() > 1 || !parts[0].trim().is_empty(),
            "empty PMD message"
        );
        Ok(Self(parts))
    }

    pub(super) fn render(&self, image: &str) -> String {
        self.0.join(image)
    }
}
