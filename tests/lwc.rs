use aplint::{Workspace, config::Config, diagnostic::Severity, manifest::Manifest};
use std::{fs, path::Path, process::Command};

fn workspace(config: &str) -> Workspace {
    Workspace::new(Config::parse(config, Path::new(".")).unwrap()).unwrap()
}

#[test]
fn decorated_modules_use_aliases_and_unicode_columns() {
    let workspace = workspace(
        r#"select=['@lwc/lwc-platform/no-wire-service']
[rules."@lwc/lwc-platform/no-wire-service"]
severity='error'"#,
    );
    let lint = workspace.linter();
    assert!(!lint.has_apex_rules());
    let src = "/* \u{1f680} */ import {register as hook} from 'wire-service';\nimport 'ui:lib';\nexport default class Panel extends LightningElement { @api value; @wire(getAccounts) accounts; }";
    let hits = lint.lint("lwc/panel/panel.js", src);
    assert_eq!(hits.len(), 1);
    let d = &hits[0];
    assert_eq!((d.line, d.column), (1, 9));
    assert_eq!(d.severity, Severity::Error);
    assert_eq!(d.category, "lwc");
    assert_eq!(d.code, "LP031");
    assert_eq!(d.rule, "no-wire-service");
    assert!(d.message.contains("wire-service"));
}

#[test]
fn only_bundle_modules_receive_import_checks() {
    let ws = workspace("select=['lp03']");
    let lint = ws.linter();
    let src = "import '@salesforce/community';\nimport '@salesforce/site';\nimport 'wire-service';";
    for path in [
        "sample.js",
        "src/sample.js",
        "aura/test/test.js",
        "src/sample.ts",
        "aura/test/testController.ts",
        "lwc/a/a.d.ts",
        "lwc/a/a.tsx",
        "lwc/a/__tests__/a.ts",
        "lwc/__mocks__/a.ts",
        "lwc/__tests__/a.ts",
        "lwc/node_modules/a.ts",
        "lwc/a/__tests__/a.js",
        "lwc/__mocks__/a.js",
        "lwc/__tests__/a.js",
        "lwc/node_modules/a.js",
        "lwc/a/a.html",
    ] {
        assert!(lint.lint(path, src).is_empty(), "{path}");
    }
    assert_eq!(lint.lint("src/lwc/sample/helpers.js", src).len(), 2);
    assert_eq!(lint.lint("src/lwc/sample/helpers.ts", src).len(), 2);
    assert!(
        workspace("select=['AL401']")
            .linter()
            .lint("lwc/a/a.js", src)
            .is_empty()
    );
    assert!(lint.lint("lwc/a/a.js", "import {").is_empty());
}

#[test]
fn typed_bundle_members_and_default_source_checks() {
    let path = "force-app/main/default/lwc/card/helper.ts";
    for member in ["CARD", "*"] {
        let manifest = Manifest::parse(&format!(
            "<Package><types><members>{member}</members><name>LightningComponentBundle</name></types></Package>"
        )).unwrap();
        assert!(manifest.includes(Path::new(path)));
        assert!(manifest.missing(&[path]).is_empty());
        assert!(!manifest.includes(Path::new("lwc/card/types.d.ts")));
        assert!(!manifest.includes(Path::new("aura/card/cardHelper.ts")));
    }
    let src = r#"import find from '@salesforce/apex/Search.find';
export function run(): void {
    // aplint-disable-next-line LT004
    find('Skip');
    find('Acme');
}"#;
    let hits = workspace("").linter().lint(path, src);
    assert_eq!(hits.len(), 1);
    assert_eq!(hits[0].code, "LT004");
    assert_eq!(hits[0].line, 5);
}

#[test]
fn regex_and_suppressions_work_alongside_import_rules() {
    let ws = workspace(
        r#"select=['lwc','Marker']
[[regex]]
name="Marker"
pattern="TODO"
files=["**/*.js"]
message="Review""#,
    );
    let hits=ws.linter().lint("lwc/s/s.js","// aplint-disable-next-line LP031\nimport 'wire-service';\nimport 'wire-service'; // NOPMD\nimport 'ui:lib'; // TODO");
    assert_eq!(hits.len(), 2);
    assert!(hits.iter().any(|d| d.code == "LP002"));
    assert!(hits.iter().any(|d| d.code == "Marker"));
    for name in ["LP002", "lp03", "lwc", "no-site-import"] {
        let config = format!("[[regex]]\nname='{name}'\npattern='x'\nfiles=['*.js']\nmessage='x'");
        assert!(Config::parse(&config, Path::new(".")).is_err(), "{name}");
    }
}

#[test]
fn bundle_manifest_cache_baseline_and_sarif() {
    let temp = tempfile::tempdir().unwrap();
    let root = temp.path();
    for path in [
        "lwc/example/example.js",
        "lwc/example/helper.js",
        "lwc/example/typed.ts",
        "lwc/example/typed.d.ts",
        "lwc/example/__tests__/example.ts",
        "lwc/other/other.ts",
        "lwc/other/other.js",
        "lwc/example/__tests__/example.js",
        "aura/a/a.js",
    ] {
        let p = root.join(path);
        fs::create_dir_all(p.parent().unwrap()).unwrap();
        fs::write(p, "import 'wire-service';").unwrap();
    }
    fs::write(root.join("package.xml"),"<Package><types><members>example</members><name>LightningComponentBundle</name></types></Package>").unwrap();
    let run = |args: &[&str]| {
        let result = Command::new(env!("CARGO_BIN_EXE_aplint"))
            .current_dir(root)
            .args(["check", ".", "--select", "LP", "--exit-zero", "--stats"])
            .args(args)
            .output()
            .unwrap();
        let log = String::from_utf8(result.stderr).unwrap();
        assert!(result.status.success(), "{log}");
        (String::from_utf8(result.stdout).unwrap(), log)
    };
    let args = ["--manifest", "package.xml", "--cache", "--format", "sarif"];
    let (first, _) = run(&args);
    let (second, log) = run(&args);
    assert_eq!(first, second);
    assert!(log.contains("hits=3"), "{log}");
    let data: serde_json::Value = serde_json::from_str(&first).unwrap();
    let rows = data["runs"][0]["results"].as_array().unwrap();
    assert_eq!(rows.len(), 3);
    assert!(rows.iter().any(|row| {
        row["locations"][0]["physicalLocation"]["artifactLocation"]["uri"]
            .as_str()
            .unwrap()
            .ends_with("lwc/example/typed.ts")
    }));
    for row in rows {
        assert_eq!(row["ruleId"], "LP031");
        assert!(
            row["locations"][0]["physicalLocation"]["artifactLocation"]["uri"]
                .as_str()
                .unwrap()
                .contains("lwc/example/")
        );
    }
    fs::write(
        root.join("lwc/example/typed.ts"),
        "export const value: number = 1;",
    )
    .unwrap();
    let (updated, log) = run(&args);
    assert!(log.contains("hits=2"), "{log}");
    assert!(!updated.contains("typed.ts"));
    run(&["--generate-baseline", "known.json"]);
    assert_eq!(
        run(&["--baseline", "known.json", "--format", "json"])
            .0
            .trim(),
        "[]"
    );
    fs::write(
        root.join("aplint.toml"),
        "[per-file-ignores]\n'helper.js'=['lwc']",
    )
    .unwrap();
    let hits: serde_json::Value = serde_json::from_str(&run(&["--format", "json"]).0).unwrap();
    assert_eq!(hits.as_array().unwrap().len(), 3);
}

#[test]
fn interop_reports_each_binding_at_its_own_location() {
    let ws = workspace("select=['LP01']");
    let hits = ws.linter().lint(
        "lwc/x/x.js",
        "import base, {
    createComponent as make, // NOPMD
    getModule as load,
    renderComponent
} from 'aura';",
    );
    let positions: Vec<_> = hits.iter().map(|d| (&*d.code, d.line, d.column)).collect();
    assert_eq!(positions, [("LP010", 1, 8), ("LP019", 3, 5)]);
}

#[test]
fn expression_selectors_are_independent_and_preserve_source_order() {
    let src = "document.querySelector('x').innerHTML = $A; process.env;";
    for (name, code) in [
        ("@lwc/lwc/no-document-query", "LW009"),
        ("no-inner-html", "LW012"),
        ("@lwc/lwc-platform/no-aura", "LP001"),
        ("no-process-env", "LP028"),
    ] {
        let ws = workspace(&format!("select=['{name}']"));
        let hits = ws.linter().lint("lwc/x/x.js", src);
        assert_eq!(hits.len(), 1, "{name}");
        assert_eq!(hits[0].code, code);
        assert_eq!(
            hits[0].severity,
            if code == "LW012" {
                Severity::Error
            } else {
                Severity::Warning
            }
        );
    }
    let ws = workspace("select=['lwc']");
    let hits = ws.linter().lint("lwc/x/x.js", "import process from 'c/process'; process.env;\n$A;\nimport 'wire-service';\nx.innerHTML; // NOPMD");
    assert_eq!(
        hits.iter().map(|d| (&*d.code, d.line)).collect::<Vec<_>>(),
        [("LP001", 2), ("LP031", 3)]
    );
}

#[test]
fn decorator_selection_and_suppression_are_independent() {
    let source = "class Card {
        @api Upper;
        @track static cache;
        @api static visible = true;
        @track() ignored; // NOPMD
        @api slot; // NOPMD
    }";
    for (selector, code, lines) in [
        ("@lwc/lwc/no-leading-uppercase-api-name", "LW013", &[1][..]),
        ("valid-track", "LW030", &[3][..]),
        ("LW028", "LW028", &[4, 4][..]),
    ] {
        let ws = workspace(&format!("select=['{selector}']"));
        let hits = ws.linter().lint("lwc/card/card.js", source);
        assert_eq!(hits.iter().map(|d| d.line).collect::<Vec<_>>(), lines);
        assert!(hits.iter().all(|d| d.code == code));
    }
}

#[test]
fn track_rejects_auto_accessors_and_ignores_unrelated_calls() {
    let ws = workspace("select=['valid-track']");
    let hits = ws.linter().lint(
        "lwc/card/card.js",
        "class Card {
            @track accessor count = 0;
            @wire(getRecords) records;
            @other() state;
            @api() label;
        }",
    );
    assert_eq!(hits.len(), 1);
    assert_eq!((&*hits[0].code, hits[0].line), ("LW030", 2));
}

#[test]
fn wire_rules_select_independently_and_handle_invalid_targets() {
    let source = "import { getRecord as read } from 'lightning/uiRecordApi';
        import { graphql } from 'lightning/graphql';
        read();
        @wire(read)
        class Panel {
            @wire(read) static accessor row;
            @wire(local) invalid;
            @wire(graphql) result({ error }) {}
            @wire(read) ok;
        }";
    for (selector, code, lines) in [
        (
            "@lwc/lwc/no-unexpected-wire-adapter-usages",
            "LW017",
            &[3][..],
        ),
        ("LW018", "LW018", &[7][..]),
        ("LW029", "LW029", &[8][..]),
        ("valid-wire", "LW031", &[4, 6, 6][..]),
    ] {
        let ws = workspace(&format!("select=['{selector}']"));
        let hits = ws.linter().lint("lwc/card/card.js", source);
        assert_eq!(
            hits.iter().map(|d| d.line).collect::<Vec<_>>(),
            lines,
            "{selector}"
        );
        assert!(hits.iter().all(|d| d.code == code));
    }
}

#[test]
fn apex_invocation_checks_respect_selectors_and_suppressions() {
    let source = "import find from '@salesforce/apex/Search.find';
        find(42);
        find('a', 'b');
        find(null); // NOPMD
        document.querySelector('div');";
    let ws = workspace(
        r#"select=['LT']
[rules."@salesforce/lightning/valid-apex-method-invocation"]
severity='error'"#,
    );
    let hits = ws.linter().lint("lwc/card/card.js", source);
    assert_eq!(hits.len(), 2);
    assert!(
        hits.iter()
            .all(|d| d.code == "LT004" && d.severity == Severity::Error)
    );
    assert!(hits[0].message.contains("named parameters"));
    assert!(hits[1].message.contains("single object"));

    let core = workspace("select=['LW']");
    let hits = core.linter().lint("lwc/card/card.js", source);
    assert_eq!(hits.len(), 1);
    assert_eq!(hits[0].code, "LW009");
}

#[test]
fn module_policies_use_project_lists_and_qualified_aliases() {
    let path = "lwc/card/card.js";
    let src = "import 'c/old';\nexport * from 'forcegen/x';\nimport('internal/x');\nimport './x';\nimport '../x';";
    let defaults = workspace("select=['LP005','LP029']");
    let hits = defaults.linter().lint(path, src);
    assert_eq!(hits.len(), 1);
    assert_eq!((hits[0].code.as_ref(), hits[0].line), ("LP029", 2));

    let custom = workspace(
        r#"select=['LP005','LP029']
[rules."@lwc/lwc-platform/no-deprecated-module-import"]
deprecated=['c/old']
[rules.no-restricted-namespaces]
namespaces=['internal','.','..']
severity='error'"#,
    );
    let hits = custom.linter().lint(path, src);
    assert_eq!(hits.len(), 2);
    assert_eq!((hits[0].code.as_ref(), hits[0].line), ("LP005", 1));
    assert_eq!(
        (hits[1].code.as_ref(), hits[1].line, hits[1].severity),
        ("LP029", 3, Severity::Error)
    );
    assert!(
        Config::parse(
            "[rules.no-restricted-namespaces]\nnamespaces=[]",
            Path::new(".")
        )
        .is_err()
    );
}

#[test]
fn lwc_import_rules_are_independently_selectable() {
    let src = "import { hidden, createContextProvider as ctx } from 'lwc';";
    for (selector, code, column) in [
        ("@lwc/lwc/no-disallowed-lwc-imports", "LW008", 10),
        ("no-create-context-provider", "LP004", 18),
    ] {
        let ws = workspace(&format!("select=['{selector}']"));
        let hits = ws.linter().lint("lwc/card/card.js", src);
        assert_eq!(hits.len(), 1);
        assert_eq!((hits[0].code.as_ref(), hits[0].column), (code, column));
    }
}

#[test]
fn directive_exceptions_are_scoped_to_rule_and_file() {
    let ws = workspace(
        r#"select=['@lwc/lwc-platform/no-inline-disable']
[rules.no-inline-disable.whitelist]
no-console=['**/lwc/card/*.js']"#,
    );
    let src = "const x = 1; // eslint-disable-line no-console, no-alert\r\n  // eslint-disable-next-line no-console\r\nrun();";
    let hits = ws.linter().lint(".hidden/lwc/card/card.js", src);
    assert_eq!(hits.len(), 1);
    assert_eq!((hits[0].line, hits[0].column), (1, 1));
    assert!(hits[0].message.contains("no-alert"));
    let hits = ws.linter().lint("lwc/other/other.js", src);
    assert_eq!(hits.len(), 3);
    assert_eq!((hits[2].line, hits[2].column), (2, 1));
    assert!(
        Config::parse(
            "[rules.no-inline-disable.whitelist]\nno-alert=['[']",
            Path::new(".")
        )
        .is_err()
    );
}

#[test]
fn dynamic_import_rules_share_the_walk_but_select_independently() {
    let src = r#"import(name/* "bad": "SMALL" */);
import('forcegen/foo' /* invalid */);
import('c/fine'); // not a hint
import(`c/${name}`);"#;
    for (selector, lines) in [
        ("no-dynamic-import-identifier", vec![1, 4]),
        ("LP029", vec![2]),
        ("@lwc/lwc-platform/valid-dynamic-import-hint", vec![1, 1, 2]),
    ] {
        let ws = workspace(&format!("select=['{selector}']"));
        let hits = ws.linter().lint("lwc/card/card.js", src);
        assert_eq!(hits.iter().map(|d| d.line).collect::<Vec<_>>(), lines);
    }
}

#[test]
fn browser_checks_select_independently_and_resolve_local_bindings() {
    let src = "window.setTimeout(run);\nthis.template.children;\nnew Event('ready');\nfunction local(window, Event) { window.setTimeout(run); new Event('ready'); }";
    for (selector, code, line, column) in [
        ("@lwc/lwc/no-async-operation", "LW005", 1, 1),
        ("no-template-children", "LW016", 2, 15),
        ("LW019", "LW019", 3, 1),
    ] {
        let ws = workspace(&format!("select=['{selector}']"));
        let hits = ws.linter().lint("lwc/card/card.js", src);
        assert_eq!(hits.len(), 1);
        assert_eq!(
            (hits[0].code.as_ref(), hits[0].line, hits[0].column),
            (code, line, column)
        );
    }
}

#[test]
fn named_eslint_directives_apply_only_to_the_target_rule_and_line() {
    let src = "setTimeout(run); // eslint-disable-line @lwc/lwc/no-async-operation\r\n\
        // eslint-disable-next-line @lwc/lwc/no-async-operation -- debounce\r\n\
        setTimeout(run); new Event('change');\r\n\
        setTimeout(run);\r\n\
        // eslint-disable-next-line @lwc/lwc/no-async-operation, @lwc/lwc/prefer-custom-event\r\n\
        setTimeout(run); new Event('change');\r\n\
        // eslint-disable-next-line\r\n\
        setTimeout(run);";
    let ws = workspace("select=['LW005','LW019']");
    let hits = ws.linter().lint("lwc/card/card.js", src);
    let found: Vec<_> = hits.iter().map(|d| (d.code.as_ref(), d.line)).collect();
    assert_eq!(found, [("LW019", 3), ("LW005", 4), ("LW005", 8)]);
}

#[test]
fn component_lifecycle_rules_respect_selection_and_class_boundaries() {
    let src = "import { api, LightningElement } from 'lwc';\n\
        class Card extends LightningElement {\n\
          constructor() { super(); this.title = 'card'; }\n\
          update() { this.label = 'new'; }\n\
          @api label;\n\
        }\n\
        class Local { update() { this.label = 'local'; } }";
    for (selector, code, line) in [
        ("@lwc/lwc/no-api-reassignments", "LW003", 4),
        ("no-attributes-during-construction", "LW006", 3),
    ] {
        let ws = workspace(&format!("select=['{selector}']"));
        let hits = ws.linter().lint("lwc/card/card.js", src);
        assert_eq!(hits.len(), 1);
        assert_eq!((hits[0].code.as_ref(), hits[0].line), (code, line));
    }
    let ws = workspace("select=['LW006']");
    for module in ["other", "lwc/helpers"] {
        assert!(
            ws.linter()
                .lint(
                    "lwc/card/card.js",
                    &src.replace("'lwc'", &format!("'{module}'"))
                )
                .is_empty()
        );
    }
}

#[test]
fn api_writes_require_the_reassignment_rule() {
    let ws = workspace("select=['LW028']");
    let src = "class Card { @api label; update() { this.label = 'new'; } }";
    assert!(ws.linter().lint("lwc/card/card.js", src).is_empty());
}

#[test]
fn newer_modules_support_project_additions_and_overrides() {
    let ws = workspace(
        r#"select=['@lwc/lwc/newer-version-available']
[rules.newer-version-available.modulesWithNewerVersions."c/old"]
replacement="c/new"
message="Migrate to c/new."
removedExports=["legacy"]
[rules.newer-version-available.modulesWithNewerVersions."lightning/uiGraphQLApi"]
replacement="c/offline"
message="Review offline usage.""#,
    );
    let hits=ws.linter().lint("lwc/card/card.js",
        "import { legacy as renamed, safe } from 'c/old';\nimport { refreshGraphQL } from 'lightning/uiGraphQLApi';");
    assert_eq!(hits.len(), 3);
    assert_eq!(hits[0].message, "Migrate to c/new.");
    assert_eq!(hits[1].column, 10);
    assert_eq!(hits[1].message, "c/new does not export legacy.");
    assert_eq!(hits[2].message, "Review offline usage.");
}

#[test]
fn graphql_upgrade_warns_about_mobile_offline_and_removed_exports() {
    let ws = workspace("select=['LW002']");
    let hits = ws.linter().lint(
        "lwc/card/card.js",
        "import { refreshGraphQL as refresh } from 'lightning/uiGraphQLApi';",
    );
    assert_eq!(hits.len(), 2);
    assert!(hits[0].message.contains("Mobile Offline"));
    assert!(
        hits[1]
            .message
            .contains("refresh on the wire adapter result")
    );
}

#[test]
fn deprecated_lifecycle_and_constructor_rules_select_independently() {
    let src = "import { LightningElement } from 'lwc';\nclass Card extends LightningElement {\nstatic observedAttributes = [];\nconstructor() { super(); this.title = 'card'; }\n}";
    for (selector, code, line) in [
        ("@lwc/lwc/no-deprecated", "LW007", 2),
        ("LW006", "LW006", 4),
    ] {
        let ws = workspace(&format!("select=['{selector}']"));
        let hits = ws.linter().lint("lwc/card/card.js", src);
        assert_eq!(hits.len(), 1);
        assert_eq!((hits[0].code.as_ref(), hits[0].line), (code, line));
    }
}
