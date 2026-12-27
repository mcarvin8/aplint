//! A bounded XPath subset compiled once per rule. Only the expression grammar
//! uses a regex. Apex matches come from the same parsed nodes as built-in rules.
use crate::{config::CustomRule, rules::Ctx, suppress};
use anyhow::{Result, anyhow};
use regex::Regex;
use std::sync::LazyLock;
use tree_sitter::{Node, Point};

#[derive(Debug, Clone)]
pub(crate) enum Query {
    All,
    Equals {
        full: bool,
        lower: bool,
        literal: String,
    },
}

impl Query {
    pub(crate) fn compile(expression: &str) -> Result<Self> {
        static GRAMMAR: LazyLock<Regex> = LazyLock::new(|| {
            Regex::new(
                r#"(?x)\A\s*//MethodCallExpression\s*
            (?:\[\s*
              (?: @(?<exact>FullMethodName|MethodName)
                | lower-case\s*\(\s*@(?<lower>FullMethodName|MethodName)\s*\) )
              \s*=\s*(?:'(?<single>[^']*)'|"(?<double>[^"]*)")\s*
            \]\s*)?\z"#,
            )
            .unwrap()
        });
        let c = GRAMMAR.captures(expression).ok_or_else(|| anyhow!(
            "expected //MethodCallExpression with an optional string equality on @FullMethodName or @MethodName (optionally wrapped in lower-case())"
        ))?;
        let Some(attr) = c.name("exact").or_else(|| c.name("lower")) else {
            return Ok(Self::All);
        };
        Ok(Self::Equals {
            full: attr.as_str() == "FullMethodName",
            lower: c.name("lower").is_some(),
            literal: c
                .name("single")
                .or_else(|| c.name("double"))
                .unwrap()
                .as_str()
                .to_owned(),
        })
    }
}

// Like PMD, stop at a computed receiver or this. Keep field names after it.
fn qualified(call: Node, name: &str, ctx: &Ctx) -> String {
    let mut parts = vec![name];
    let mut receiver = call.child_by_field_name("object");
    while let Some(node) = receiver {
        match node.kind() {
            "identifier" => {
                parts.push(ctx.text(node));
                break;
            }
            "field_access" => {
                if let Some(field) = node.child_by_field_name("field") {
                    parts.push(ctx.text(field));
                }
                receiver = node.child_by_field_name("object");
            }
            _ => break,
        }
    }
    parts.reverse();
    parts.join(".")
}

pub(crate) fn check<'a>(
    call: Node,
    ctx: &Ctx,
    queries: &[(&'a CustomRule, &Query)],
    out: &mut Vec<(Point, &'a CustomRule)>,
) {
    let Some(method) = call.child_by_field_name("name") else {
        return;
    };
    let name = ctx.text(method);
    let mut qualified_name = None;
    let mut lower_method = None;
    let mut lower_full = None;
    for &(rule, query) in queries {
        if let Query::Equals {
            full,
            lower,
            literal,
        } = query
        {
            let value = if *full {
                qualified_name
                    .get_or_insert_with(|| qualified(call, name, ctx))
                    .as_str()
            } else {
                name
            };
            let equal = if *lower {
                let cached = if *full {
                    &mut lower_full
                } else {
                    &mut lower_method
                };
                cached.get_or_insert_with(|| value.to_lowercase()) == literal
            } else {
                value == literal
            };
            if !equal {
                continue;
            }
        }
        if ctx.may_suppress && suppress::by_annotation(call, &rule.name, &rule.name, ctx) {
            continue;
        }
        out.push((call.start_position(), rule));
    }
}
