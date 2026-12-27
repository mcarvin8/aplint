//! SARIF 2.1.0 output, for GitHub code scanning and other SARIF viewers.

use crate::diagnostic::{Diagnostic, Severity};
use crate::rules::Rule;
use serde_json::{Value, json};

const SCHEMA: &str = "https://json.schemastore.org/sarif-2.1.0.json";

fn level(s: Severity) -> &'static str {
    match s {
        Severity::Error => "error",
        Severity::Warning => "warning",
        Severity::Info => "note",
    }
}

/// A SARIF log with one run: the rules that ran, and their findings.
pub fn to_sarif(diags: &[Diagnostic], rules: &[&dyn Rule]) -> Value {
    report(diags, rules, &[])
}

/// Include all selected workspace rules, including custom descriptors.
pub fn workspace_report(diags: &[Diagnostic], workspace: &crate::Workspace) -> Value {
    report(diags, workspace.rules(), workspace.custom_rules())
}

fn report(
    diags: &[Diagnostic],
    rules: &[&dyn Rule],
    custom: &[crate::config::CustomRule],
) -> Value {
    let mut rule_list: Vec<Value> = rules
        .iter()
        .map(|r| {
            let m = r.meta();
            json!({
                "id": m.code,
                "name": m.name,
                "shortDescription": { "text": m.description },
                "helpUri": m.help_url(),
                "defaultConfiguration": { "level": level(m.severity) },
                "properties": { "tags": [m.category.as_str()] },
            })
        })
        .collect();
    rule_list.extend(custom.iter().map(|r| {
        json!({
            "id": r.name, "name": r.name,
            "shortDescription": { "text": r.message },
            "defaultConfiguration": { "level": level(r.severity) },
            "properties": { "tags": [r.category()] },
        })
    }));
    let results: Vec<Value> = diags
        .iter()
        .map(|d| {
            let mut result = json!({
                "ruleId": d.code,
                "level": level(d.severity),
                "message": { "text": d.message },
                "locations": [{
                    "physicalLocation": {
                        "artifactLocation": { "uri": uri(&d.path) },
                        "region": { "startLine": d.line, "startColumn": d.column },
                    }
                }],
            });
            if let Some(i) = rules
                .iter()
                .position(|r| r.meta().code == d.code)
                .or_else(|| {
                    custom
                        .iter()
                        .position(|r| r.name == d.code)
                        .map(|i| rules.len() + i)
                })
            {
                result["ruleIndex"] = json!(i);
            }
            result
        })
        .collect();
    json!({
        "$schema": SCHEMA,
        "version": "2.1.0",
        "runs": [{
            "tool": {
                "driver": {
                    "name": "aplint",
                    "version": env!("CARGO_PKG_VERSION"),
                    "informationUri": env!("CARGO_PKG_REPOSITORY"),
                    "rules": rule_list,
                }
            },
            "columnKind": "unicodeCodePoints",
            "results": results,
        }]
    })
}

/// A file path as a SARIF URI: relative paths stay relative (GitHub resolves
/// them against the repository root), with `/` separators and percent-encoding.
fn uri(path: &str) -> String {
    let p = path.replace('\\', "/");
    let mut p = p.as_str();
    while let Some(rest) = p.strip_prefix("./") {
        p = rest;
    }
    // `C:/x` is absolute on Windows; it becomes `file:///C:/x`.
    let windows_abs = matches!(p.as_bytes(), [d, b':', b'/', ..] if d.is_ascii_alphabetic());
    let prefix = if windows_abs {
        "file:///"
    } else if p.starts_with('/') {
        "file://"
    } else {
        ""
    };
    let mut out = String::from(prefix);
    for b in p.bytes() {
        if b.is_ascii_alphanumeric() || b"-._~/:".contains(&b) {
            out.push(b as char);
        } else {
            out.push_str(&format!("%{b:02X}"));
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::uri;

    #[test]
    fn uris() {
        assert_eq!(uri("force-app/A.cls"), "force-app/A.cls");
        assert_eq!(uri("./force-app\\A.cls"), "force-app/A.cls");
        assert_eq!(uri("Data Recipes/A.cls"), "Data%20Recipes/A.cls");
        assert_eq!(uri("/home/u/A.cls"), "file:///home/u/A.cls");
        assert_eq!(uri("C:\\proj\\A.cls"), "file:///C:/proj/A.cls");
        assert_eq!(uri("é.cls"), "%C3%A9.cls");
    }
}
