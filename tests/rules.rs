//! Fixture tests for every rule.
//!
//! Each file in `tests/fixtures/rules/` is named after the rule it tests
//! (`AL401.cls`, or `AL401_<variant>.cls`; flows are `AL7xx.flow-meta.xml`) and
//! is linted with that rule only. Lines that should produce a finding contain
//! `expect: AL401` (`// expect: AL401` in Apex, `<!-- expect: AL701 -->` in a
//! flow; repeat the code, comma-separated, for several findings on one line).
//! The test fails on any missing or unexpected finding. An Apex fixture may
//! have a `-meta.xml` beside it for its API version.

use aplint::{Linter, rules};
use std::fs;
use std::path::Path;

fn expected(src: &str, code: &str) -> Vec<usize> {
    let mut out = Vec::new();
    for (i, line) in src.lines().enumerate() {
        if let Some((_, rest)) = line.split_once("expect:") {
            let rest = rest
                .split("-->")
                .next()
                .unwrap()
                .split("*/")
                .next()
                .unwrap();
            for c in rest.split(',').map(str::trim) {
                if c == code {
                    out.push(i + 1);
                }
            }
        }
    }
    out
}

#[test]
fn typed_lwc_fixtures() {
    let selected = rules::all()
        .into_iter()
        .filter(|rule| rule.meta().category == rules::Category::Lwc)
        .collect::<Vec<_>>();
    let linter = Linter::new(selected.clone());
    for file in ["calls.ts", "imports.ts", "panel.ts"] {
        let src = fs::read_to_string(Path::new("tests/fixtures/lwc-ts").join(file)).unwrap();
        let hits = linter.lint(&format!("lwc/example/{file}"), &src);
        for rule in &selected {
            let code = rule.meta().code;
            let lines = hits
                .iter()
                .filter(|hit| hit.code == code)
                .map(|hit| hit.line)
                .collect::<Vec<_>>();
            assert_eq!(lines, expected(&src, code), "{file} {code}");
        }
    }
}

#[test]
fn rule_fixtures() {
    let dir = Path::new("tests/fixtures/rules");
    let all = rules::all();
    let mut failures = Vec::new();
    let mut tested = std::collections::BTreeSet::new();

    let mut entries: Vec<_> = fs::read_dir(dir)
        .unwrap()
        .flatten()
        .map(|e| e.path())
        // An Apex fixture's `-meta.xml` (its API version) isn't a fixture.
        .filter(|p| {
            let p = p.to_str().unwrap();
            aplint::flow::is_flow_path(p)
                || p.ends_with(".permissionset-meta.xml")
                || !p.ends_with("-meta.xml")
        })
        .collect();
    entries.sort();
    // Every fixture flow, for rules that follow subflows across files.
    let flows: Vec<(String, String)> = entries
        .iter()
        .filter(|p| p.to_str().is_some_and(aplint::flow::is_flow_path))
        .map(|p| {
            let name = p.to_str().unwrap().to_string();
            (name, fs::read_to_string(p).unwrap())
        })
        .collect();
    for path in entries {
        let file = path.file_name().unwrap().to_str().unwrap();
        let code = file.split(['_', '.']).next().unwrap();
        let rule = all
            .iter()
            .find(|r| r.meta().code == code)
            .unwrap_or_else(|| panic!("{}: no rule with code {code}", path.display()));
        let src = fs::read_to_string(&path).unwrap();
        // Keep intentional trailing spaces visible in the fixture.
        let src = if code == "AL901" {
            src.replace("<SPACE>", " ")
        } else {
            src
        };
        let want = expected(&src, code);
        if !want.is_empty() {
            tested.insert(code.to_string());
        }
        let mut options = rules::options::Options::default();
        if code == "LP005" {
            options
                .deprecated_modules
                .deprecated
                .push("c/legacy".into());
        }
        let mut linter = Linter::with_options(vec![*rule], options);
        if rule.meta().category == rules::Category::Graph {
            linter.set_apex([src.as_str()]);
        }
        if linter.needs_all_flows() {
            linter.set_flows(&flows);
        }
        let shown = if rule.meta().category == rules::Category::Lwc {
            Path::new("lwc/example").join(file)
        } else if matches!(
            rule.meta().category,
            rules::Category::Aura | rules::Category::Locker
        ) {
            Path::new("aura/example/exampleController.js").to_owned()
        } else {
            path.clone()
        };
        let findings = if rule.meta().category == rules::Category::Metadata {
            let tmp = tempfile::tempdir().unwrap();
            let root = tmp.path();
            fs::write(
                root.join("sfdx-project.json"),
                r#"{"packageDirectories":[{"path":"."}]}"#,
            )
            .unwrap();
            if file.ends_with(".js") {
                let bundle = root.join("lwc/example");
                fs::create_dir_all(&bundle).unwrap();
                fs::write(bundle.join(file), &src).unwrap();
                fs::write(
                    root.join("Service.cls"),
                    "public class Service { public static void hidden() {} }",
                )
                .unwrap();
            } else {
                fs::write(root.join(file), &src).unwrap();
            }
            let mut config = aplint::config::Config::new(root);
            config.complete_apex_classes = true;
            config.complete_custom_objects = true;
            config.complete_custom_fields = true;
            config.complete_flows = true;
            config.select = vec![code.to_owned()];
            aplint::Workspace::new(config)
                .unwrap()
                .lint(&[root])
                .unwrap()
                .diagnostics
        } else {
            linter.lint(shown.to_str().unwrap(), &src)
        };
        let got: Vec<usize> = findings.into_iter().map(|d| d.line).collect();
        if got != want {
            failures.push(format!(
                "{}: expected findings on lines {want:?}, got {got:?}",
                path.display()
            ));
        }
    }

    for r in &all {
        if !tested.contains(r.meta().code) {
            failures.push(format!(
                "{} ({}) has no fixture with an expected finding",
                r.meta().code,
                r.meta().name
            ));
        }
    }
    assert!(failures.is_empty(), "\n{}\n", failures.join("\n"));
}

#[test]
fn only_cross_file_rules_need_all_flows() {
    for r in rules::all() {
        let cross = matches!(r.meta().code, "AL701" | "AL708" | "AL709" | "AL710");
        assert_eq!(
            Linter::new(vec![r]).needs_all_flows(),
            cross,
            "{}",
            r.meta().code
        );
    }
}
