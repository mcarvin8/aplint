use aplint::{Workspace, config::Config, diagnostic::Severity, manifest::Manifest};
use std::{fs, path::Path, process::Command};

const SCRIPT: &str = "({ fire: function() { $A.getEvt('c:Ready').fire(); } })";
const PATH: &str = "force-app/main/default/aura/Card/CardController.js";

fn workspace(config: &str) -> Workspace {
    Workspace::new(Config::parse(config, Path::new(".")).unwrap()).unwrap()
}

#[test]
fn script_scope_and_selectors() {
    for selector in [
        "AU",
        "aura",
        "AU003",
        "getevt-markup-prefix",
        "@salesforce/aura/getevt-markup-prefix",
    ] {
        let ws = workspace(&format!("select=['{selector}']"));
        let lint = ws.linter();
        assert!(!lint.has_apex_rules());
        let hits = lint.lint(PATH, SCRIPT);
        assert_eq!(hits.len(), 1, "{selector}");
        assert_eq!(hits[0].code, "AU003");
        assert_eq!(hits[0].category, "aura");
        assert_eq!(hits[0].severity, Severity::Warning);
    }
    let ws = workspace("select=['aura']");
    for path in [
        "CardController.js",
        "aura/Card/OtherController.js",
        "aura/Card/Card.js",
        "aura/Card/CardController.ts",
        "aura/Card/CardController.js-meta.xml",
        "aura/Card/__tests__/CardController.js",
        "aura/__tests__/__tests__Controller.js",
        "aura/Card/Card.cmp",
        "lwc/Card/CardController.js",
        "other/Card/CardHelper.js",
    ] {
        assert!(ws.linter().lint(path, SCRIPT).is_empty(), "{path}");
    }
    assert!(
        workspace("select=['lwc']")
            .linter()
            .lint(PATH, SCRIPT)
            .is_empty()
    );
    assert!(
        workspace("ignore=['aura']")
            .linter()
            .lint(PATH, SCRIPT)
            .is_empty()
    );
    let all = workspace("");
    let hits = all.linter().lint(PATH, SCRIPT);
    assert_eq!(hits.len(), 1);
    assert_eq!(hits[0].code, "AU003");
}

#[test]
fn locations_match_eslint_and_suppressions_preserve_other_findings() {
    let ws = workspace("select=['AU003']\n[rules.AU003]\nseverity='error'");
    let lint = ws.linter();
    let hits = lint.lint(PATH, include_str!("fixtures/rules/AU003.js"));
    assert_eq!(
        hits.iter().map(|d| (d.line, d.column)).collect::<Vec<_>>(),
        [(3, 9), (4, 21), (5, 9)]
    );
    let hits = lint.lint(
        PATH,
        "// aplint-disable-next-line AU003\n$A.getEvt('a');\n/* \u{1f680} */ $A.getEvt('b');",
    );
    assert_eq!(hits.len(), 1);
    assert_eq!(
        (hits[0].line, hits[0].column, hits[0].severity),
        (3, 9, Severity::Error)
    );
    assert!(
        lint.lint(PATH, "({fire: function() { $A.getEvt(")
            .is_empty()
    );
}

#[test]
fn aura_manifest_is_distinct_from_lwc() {
    let manifest = |kind: &str, name: &str| {
        Manifest::parse(&format!(
            "<Package><types><members>{name}</members><name>{kind}</name></types></Package>"
        ))
        .unwrap()
    };
    let named = manifest("AuraDefinitionBundle", "CARD");
    assert!(named.includes(Path::new(PATH)));
    assert!(!named.includes(Path::new("lwc/Card/Card.js")));
    assert!(!named.includes(Path::new("aura/Card/CardTest.js")));
    assert!(!named.includes(Path::new("aura/Other/OtherHelper.js")));
    assert!(!manifest("LightningComponentBundle", "*").includes(Path::new(PATH)));
    assert!(
        manifest("AuraDefinitionBundle", "*").includes(Path::new("aura/Other/OtherRenderer.js"))
    );
    assert_eq!(
        named.missing(&["lwc/Card/Card.js"]),
        ["AuraDefinitionBundle CARD"]
    );
    assert!(named.missing(&[PATH]).is_empty());
}

#[test]
fn cli_manifest_and_cache_discover_the_same_scripts() {
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path();
    for file in [
        "aura/Card/CardController.js",
        "aura/Card/CardHelper.js",
        "aura/Card/CardRenderer.js",
        "aura/Card/CardTest.js",
        "aura/Other/OtherHelper.js",
        "lwc/Card/Card.js",
    ] {
        let path = root.join(file);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, SCRIPT).unwrap();
    }
    fs::write(root.join("package.xml"),"<Package><types><members>card</members><name>AuraDefinitionBundle</name></types></Package>").unwrap();
    let run = |extra: &[&str]| {
        let out = Command::new(env!("CARGO_BIN_EXE_aplint"))
            .current_dir(root)
            .args([
                "check",
                ".",
                "--select",
                "aura",
                "--stats",
                "--exit-zero",
                "--format",
                "sarif",
            ])
            .args(extra)
            .output()
            .unwrap();
        let log = String::from_utf8(out.stderr).unwrap();
        assert!(out.status.success(), "{log}");
        let data: serde_json::Value = serde_json::from_slice(&out.stdout).unwrap();
        (data["runs"][0]["results"].as_array().unwrap().clone(), log)
    };
    assert_eq!(run(&[]).0.len(), 4);
    let args = ["--manifest", "package.xml", "--cache"];
    let cold = run(&args).0;
    let (warm, log) = run(&args);
    assert_eq!(cold, warm);
    assert_eq!(warm.len(), 3);
    assert!(log.contains("hits=3"), "{log}");
    for row in warm {
        assert_eq!(row["ruleId"], "AU003");
        assert!(
            row["locations"][0]["physicalLocation"]["artifactLocation"]["uri"]
                .as_str()
                .unwrap()
                .replace('\\', "/")
                .contains("aura/Card/")
        );
    }
}

#[test]
fn deprecated_apis_select_independently_and_preserve_nested_calls() {
    let script = "$A.error($A.newCmp($A.get('e.c:Ready')));";
    for (selector, code, column) in [
        ("@salesforce/aura/no-deprecated-aura-error", "AU004", 1),
        ("no-deprecated-component-creation", "AU005", 10),
        ("AU006", "AU006", 20),
    ] {
        let ws = workspace(&format!("select=['{selector}']"));
        let hits = ws.linter().lint(PATH, script);
        assert_eq!(hits.len(), 1, "{selector}");
        assert_eq!((hits[0].code.as_ref(), hits[0].column), (code, column));
    }
    let ws =
        workspace("select=['aura']\nignore=['AU001','AU005']\n[rules.AU004]\nseverity='error'");
    let hits = ws.linter().lint(PATH, script);
    assert_eq!(hits.len(), 2);
    assert_eq!(
        (hits[0].code.as_ref(), hits[0].severity),
        ("AU004", Severity::Error)
    );
    assert_eq!(
        (hits[1].code.as_ref(), hits[1].severity),
        ("AU006", Severity::Warning)
    );
    assert!(ws.linter().lint("lwc/Card/Card.js", script).is_empty());
}

#[test]
fn deprecated_calls_support_targeted_suppression() {
    let ws = workspace("select=['aura']");
    let hits = ws.linter().lint(
        PATH,
        "// aplint-disable-next-line AU004\n$A.error($A.get('e.c:Ready'));",
    );
    let all = ws.linter().lint(PATH, "$A.error('bad');");
    let mut codes: Vec<&str> = all.iter().map(|hit| hit.code.as_ref()).collect();
    codes.sort_unstable();
    assert_eq!(codes, ["AU001", "AU004"]);
    // Suppressing AU004 leaves the independent API and nested event checks.
    assert_eq!(hits.len(), 2);
    assert_eq!(hits[0].code, "AU001");
    assert_eq!(hits[1].code, "AU006");
}

#[test]
fn api_selection_and_scope_are_independent_of_deprecation_rules() {
    let ws = workspace("select=['@salesforce/aura/aura-api']\n[rules.AU001]\nseverity='error'");
    let lint = ws.linter();
    let hits = lint.lint(PATH, "$A.error('bad'); $A.newCmp(); $A.get('e.c:Ready');");
    assert_eq!(hits.len(), 1);
    assert_eq!(hits[0].code, "AU001");
    assert_eq!(hits[0].severity, Severity::Error);
    assert!(hits[0].message.contains("error"));
    assert!(
        lint.lint(PATH, "const $A = custom; $A.privateApi();")
            .is_empty()
    );
    assert!(
        lint.lint(PATH, "// aplint-disable-next-line AU001\n$A.invalid();")
            .is_empty()
    );
    let hits = lint.lint(PATH, "/* test */ window.$A['util'].addClass();");
    assert_eq!(hits.len(), 1);
    assert_eq!(hits[0].column, 12);
    assert!(hits[0].message.contains("dot notation"));
    let deprecated = workspace("select=['aura']\nignore=['aura-api']");
    let hits = deprecated
        .linter()
        .lint(PATH, "$A.invalid(); $A.error('bad');");
    assert_eq!(hits.len(), 1);
    assert_eq!(hits[0].code, "AU004");
}

#[test]
fn locker_requires_explicit_selection() {
    let src = "Array.missing(); document.invalid; window.top;";
    for config in ["", "select=['aura']", "select=['ALL']\nignore=['locker']"] {
        assert!(
            workspace(config).linter().lint(PATH, src).is_empty(),
            "{config}"
        );
    }
    for selector in ["locker", "AU", "ALL"] {
        let ws = workspace(&format!("select=['{selector}']"));
        let hits = ws.linter().lint(PATH, src);
        assert_eq!(
            hits.iter().map(|h| h.code.as_ref()).collect::<Vec<_>>(),
            ["AU002", "AU007", "AU008"]
        );
        assert!(hits.iter().all(|h| h.category == "locker"));
    }
    for (selector, code) in [
        ("AU002", "AU002"),
        ("secure-document", "AU007"),
        ("@salesforce/aura/secure-window", "AU008"),
    ] {
        let ws = workspace(&format!("select=['{selector}']"));
        let hits = ws.linter().lint(PATH, src);
        assert_eq!(hits.len(), 1);
        assert_eq!(hits[0].code, code);
    }
}
