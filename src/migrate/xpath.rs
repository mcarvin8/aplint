//! Convert only inline rules whose behavior the native call matcher can preserve.
use super::{Migration, XPathSpec};
use crate::{diagnostic::Severity, rules::Rule};
use anyhow::{Context, Result, bail, ensure};
use roxmltree::Node;

const CURRENT: &str = "net.sourceforge.pmd.lang.rule.xpath.XPathRule";

impl Migration {
    pub(super) fn inline(&mut self, node: Node, all: &[&dyn Rule]) {
        let position = node.document().text_pos_at(node.range().start);
        let name = node.attribute("name").unwrap_or("<unnamed>");
        let class = node.attribute("class").unwrap_or("<missing>");
        let language = node.attribute("language").unwrap_or("unspecified");
        let (kind, reason) = match class {
            CURRENT => match parse_rule(node, all) {
                Ok(spec) => {
                    if self.xpath.iter().any(|r| r.name.eq_ignore_ascii_case(name)) {
                        ("XPath", "duplicate rule name".to_owned())
                    } else {
                        self.select.insert(spec.name.clone());
                        self.xpath.push(spec);
                        return;
                    }
                }
                Err(error) => ("XPath", format!("{error:#}")),
            },
            "net.sourceforge.pmd.lang.rule.XPathRule"
            | "net.sourceforge.pmd.lang.apex.rule.ApexXPathRule" => {
                ("XPath", "legacy XPath class".to_owned())
            }
            _ => ("inline", "unknown rule class".to_owned()),
        };
        self.skip(format!(
            "PMD {kind} rule {name:?} ({class:?}, language {language:?}) at {position}. {reason}. Keep this check in PMD."
        ));
    }
}

fn parse_rule(node: Node, all: &[&dyn Rule]) -> Result<XPathSpec> {
    ensure!(
        node.attribute("language") == Some("apex"),
        "requires language apex"
    );
    for attr in node.attributes() {
        match attr.name() {
            "name" | "class" | "language" | "message" | "externalInfoUrl" | "since" => (),
            key => bail!("unsupported rule attribute {key}"),
        }
    }
    let name = node.attribute("name").context("missing rule name")?;
    let message = node.attribute("message").context("missing message")?;
    ensure!(!message.contains(['{', '}']), "requires a literal message");
    let mut priority = None;
    let mut expression = None;
    for child in node.children().filter(Node::is_element) {
        match child.tag_name().name() {
            "description" | "example" => (),
            "priority" => {
                ensure!(priority.is_none(), "duplicate priority");
                priority = Some(match text(child).trim() {
                    "1" | "2" => Severity::Error,
                    "3" => Severity::Warning,
                    "4" | "5" => Severity::Info,
                    _ => bail!("invalid PMD priority"),
                });
            }
            "properties" => {
                for property in child.children().filter(Node::is_element) {
                    ensure!(expression.is_none(), "additional rule properties");
                    expression = Some(xpath_value(property)?);
                }
            }
            key => bail!("unsupported rule element {key}"),
        }
    }
    let spec = XPathSpec {
        name: name.into(),
        expression: expression.context("missing xpath property")?,
        message: message.into(),
        // PMD 7.23.0 uses priority 5 for an omitted XML priority.
        severity: Some(priority.unwrap_or(Severity::Info)),
    };
    spec.compile(all, &[])?;
    Ok(spec)
}

// A value can span multiple CDATA/text nodes. Never accept just the first fragment.
fn text(node: Node) -> String {
    node.children()
        .filter(Node::is_text)
        .filter_map(|n| n.text())
        .collect()
}

fn xpath_value(property: Node) -> Result<String> {
    ensure!(
        property.tag_name().name() == "property",
        "expected property"
    );
    let key = property
        .attribute("name")
        .context("missing property name")?;
    ensure!(key == "xpath", "unsupported property {key}");
    for attr in property.attributes() {
        ensure!(
            matches!(attr.name(), "name" | "value"),
            "unsupported property attribute {}",
            attr.name()
        );
    }
    let mut value = property.attribute("value").map(str::to_owned);
    for child in property.children().filter(Node::is_element) {
        ensure!(child.tag_name().name() == "value", "expected xpath value");
        ensure!(value.is_none(), "duplicate xpath value");
        ensure!(
            !child.children().any(|n| n.is_element()),
            "nested xpath markup"
        );
        value = Some(text(child));
    }
    Ok(value.context("missing xpath value")?.trim().to_owned())
}
