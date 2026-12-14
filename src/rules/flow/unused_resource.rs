use crate::flow::{FlowCtx, descendants, name, tag};
use crate::rules::prelude::*;
use std::collections::HashSet;

pub struct UnusedResource;

/// Resources: elements other elements refer to by name.
const RESOURCE_TAGS: &[&str] = &[
    "dynamicChoiceSets",
    "choices",
    "variables",
    "constants",
    "formulas",
    "textTemplates",
];

enum Holder {
    /// The text is a reference, like `var` or `var.Field`.
    Direct,
    /// The text may hold `{!var}` merge fields.
    Expression,
}

/// Which kind of reference holder an element with tag `t` is (Flow
/// Scanner's `DIRECT_REF_HOLDERS` and `EXPRESSION_REF_HOLDERS`). Flow
/// Scanner's expression list is missing two commas, so it never reads
/// `stringValue` or a formula's `expression`; aplint does, so a resource
/// used only there isn't unused.
fn holder(t: &str) -> Option<Holder> {
    let h = match t {
        "assignNextValueToReference"
        | "assignToReference"
        | "assignRecordIdToReference"
        | "choiceReferences"
        | "collectionReference"
        | "defaultSelectedChoiceReference"
        | "elementReference"
        | "eventSource"
        | "field"
        | "inputReference"
        | "leftValueReference"
        | "objectFieldReference"
        | "outputFieldApiName"
        | "outputReference" => Holder::Direct,
        "text" | "fieldText" | "choiceText" | "stringValue" | "expression"
        | "formulaExpression" => Holder::Expression,
        _ => return None,
    };
    Some(h)
}

/// The `{!...}` merge fields in `text`, without the braces.
fn merge_fields(text: &str) -> impl Iterator<Item = &str> {
    text.match_indices("{!").map(move |(i, _)| {
        let rest = &text[i + 2..];
        &rest[..rest.find('}').unwrap_or(rest.len())]
    })
}

impl Rule for UnusedResource {
    fn meta(&self) -> &'static Meta {
        &Meta {
            code: "AL715",
            name: "UnusedResource",
            category: Category::Flow,
            severity: Severity::Warning,
            description: "Resources (variables, constants, formulas, text templates, choices) that nothing refers to should be removed.",
            kinds: &[],
        }
    }

    fn check_flow(&self, ctx: &mut FlowCtx) {
        let flow = ctx.flow;
        let root = flow.root();
        // Every dot-separated part of every reference.
        let mut used: HashSet<&str> = HashSet::new();
        for n in root.descendants().filter(|n| n.is_element()) {
            let t = tag(n);
            if holder(t).is_none() {
                continue;
            }
            let Some(text) = n.text().map(str::trim).filter(|t| !t.is_empty()) else {
                continue;
            };
            match holder(t) {
                Some(Holder::Direct) => used.extend(text.split('.')),
                Some(Holder::Expression) => {
                    used.extend(merge_fields(text).flat_map(|r| r.split('.')))
                }
                None => {}
            }
        }
        let unused: Vec<_> = RESOURCE_TAGS
            .iter()
            .flat_map(|t| descendants(root, t))
            .filter(|r| !name(*r).is_some_and(|n| used.contains(n)))
            .collect();
        for r in unused {
            let n = name(r).unwrap_or_default();
            ctx.report(r, format!("'{n}' ({}) is never used", tag(r)));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::merge_fields;

    #[test]
    fn merge_fields_are_extracted() {
        let got: Vec<_> = merge_fields("Hi {!name}, {!$Record.Owner.Name} {!open").collect();
        assert_eq!(got, vec!["name", "$Record.Owner.Name", "open"]);
    }
}
