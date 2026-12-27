use aplint::{Workspace, config::Config, diagnostic::Severity, sarif};
use std::{fs, path::Path, process::Command};

const POLICY: &str = r#"
[[xpath]]
name = "NoDebug"
expression = "//MethodCallExpression[lower-case(@FullMethodName) = 'system.debug']"
message = "Remove debug logging"
severity = "error"
"#;

fn config(toml: &str) -> Config {
    Config::parse(toml, Path::new(".")).unwrap()
}

#[test]
fn method_calls_use_apex_nodes_and_pmd_receiver_names() {
    let ws = Workspace::new(config(&format!(
        r#"
select = ["xpath"]
{POLICY}
[[xpath]]
name = "Exact"
message = "Exact method"
expression = '//MethodCallExpression[ @MethodName = "debug" ]'
[[xpath]]
name = "Bare"
message = "No receiver"
expression = "//MethodCallExpression[@FullMethodName='debug']"
[[xpath]]
name = "Every"
message = "Every call"
expression = "//MethodCallExpression"
[[xpath]]
name = "Field"
message = "Field chain"
expression = "//MethodCallExpression[lower-case(@FullMethodName)='a.b.debug']"
[[xpath]]
name = "Folded"
message = "Any receiver"
expression = "//MethodCallExpression[lower-case(@MethodName)='debug']"
"#
    )))
    .unwrap();
    let src = "class C { void f(){
    /* caf? */ System.DeBuG(debug());
    this.debug();
    A.b?.debug();
    getObj().debug();
    String s = 'System.debug()'; // System.debug();
}}";
    let lint = ws.linter();
    assert!(lint.has_apex_rules());
    assert!(!lint.has_text_rules_for(Path::new("C.txt")));
    assert!(lint.lint("C.txt", src).is_empty());
    let ds = lint.lint("C.cls", src);
    let hits = |code: &str| {
        ds.iter()
            .filter(|d| d.code == code)
            .map(|d| (d.line, d.column))
            .collect::<Vec<_>>()
    };
    assert_eq!(hits("NoDebug"), [(2, 16)]);
    assert_eq!(hits("Bare"), [(2, 29), (3, 5), (5, 5)]);
    assert_eq!(hits("Exact"), [(2, 29), (3, 5), (4, 5), (5, 5)]);
    assert_eq!(hits("Field"), [(4, 5)]);
    assert_eq!(hits("Every").len(), 6);
    assert_eq!(hits("Folded").len(), 5);
    let d = ds.iter().find(|d| d.code == "NoDebug").unwrap();
    assert_eq!(d.severity, Severity::Error);
    assert_eq!(d.category, "xpath");
    assert_eq!(d.message, "Remove debug logging");
    assert_eq!(ds[0].severity, Severity::Warning);
    let report = sarif::workspace_report(&ds, &ws);
    assert_eq!(
        report["runs"][0]["tool"]["driver"]["rules"][0]["properties"]["tags"][0],
        "xpath"
    );
}

#[test]
fn selection_suppression_and_shared_dispatch() {
    let cfg = config(&format!(
        r#"
select = ["AL401", "nodebug"]
[per-file-ignores]
"*.trigger" = ["xpath"]
{POLICY}
[[regex]]
name = "Text"
pattern = "debug"
message = "Text"
files = ["*.cls"]
"#
    ));
    assert_eq!(cfg.ignored_codes(Path::new("A.trigger")), ["NoDebug"]);
    let src = "class Example {
    @SuppressWarnings('PMD.NoDebug') void old() { System.debug(1); }
    void f(){
        System.debug(1); // NOPMD
        // aplint-disable-next-line NoDebug
        System.debug(2);
        try { System.debug(3); } catch(Exception e){}
    }
}";
    let ws = Workspace::new(cfg.clone()).unwrap();
    let ds = ws.linter().lint("C.cls", src);
    assert_eq!(
        ds.iter().map(|d| d.code.as_ref()).collect::<Vec<_>>(),
        ["NoDebug", "AL401"]
    );
    assert_eq!(ds[0].line, 7);
    let text = Workspace::with_selectors(cfg.clone(), &["regex".into()], &[]).unwrap();
    assert!(!text.linter().has_apex_rules());
    assert_eq!(text.custom_rules()[0].name, "Text");
    let ignored = Workspace::with_selectors(cfg, &[], &["xpath".into()]).unwrap();
    assert!(ignored.custom_rules().is_empty());
}

#[test]
fn rejects_unknown_syntax_and_collisions() {
    for expr in [
        "",
        "//Method",
        "//MethodCallExpression[@Name='x']",
        "//MethodCallExpression[@MethodName='a'] or true()",
        "//MethodCallExpression[@MethodName=$name]",
        "//MethodCallExpression[lower-case(@MethodName='foo']",
    ] {
        let src = format!("[[xpath]]\nname='Custom'\nmessage='Warn'\nexpression={expr:?}");
        assert!(Config::parse(&src, Path::new(".")).is_err(), "{expr}");
    }
    for invalid in [
        POLICY.replace("NoDebug", "xpath"),
        POLICY.replace("NoDebug", "AL401"),
        POLICY.replace("Remove debug logging", " "),
        POLICY.replace("Remove debug logging", "bad\\nmessage"),
        format!("{POLICY}{}", POLICY.replace("NoDebug", "nodebug")),
        format!("{POLICY}\n[[regex]]\nname='nodebug'\npattern='x'\nmessage='x'\nfiles=['*.cls']"),
    ] {
        assert!(
            Config::parse(&invalid, Path::new(".")).is_err(),
            "{invalid}"
        );
    }
}

#[test]
fn cli_reports_xpath_and_invalidates_cached_calls() {
    let dir = tempfile::tempdir().unwrap();
    let run = |args: &[&str]| {
        let out = Command::new(env!("CARGO_BIN_EXE_aplint"))
            .current_dir(dir.path())
            .args(args)
            .output()
            .unwrap();
        assert!(out.status.success(), "{out:?}");
        (
            String::from_utf8(out.stdout).unwrap(),
            String::from_utf8(out.stderr).unwrap(),
        )
    };
    let file = dir.path().join("aplint.toml");
    fs::write(&file, POLICY).unwrap();
    fs::write(
        dir.path().join("A.trigger"),
        "trigger A on Account(before insert) {System.debug(1);}",
    )
    .unwrap();
    let (rules, _) = run(&["rules", "--select", "xpath"]);
    assert!(rules.contains("xpath") && rules.contains("NoDebug"));
    let (rules, _) = run(&["rules", "--format", "json", "--select", "xpath"]);
    assert_eq!(
        serde_json::from_str::<serde_json::Value>(&rules).unwrap()[0]["category"],
        "xpath"
    );
    let check = || {
        run(&[
            "check",
            ".",
            "--cache",
            "--stats",
            "--select",
            "xpath",
            "--exit-zero",
            "--format",
            "json",
        ])
    };
    let (cold, _) = check();
    assert!(cold.contains("xpath"));
    let (warm, stats) = check();
    assert_eq!(cold, warm);
    assert!(stats.contains("hits=1"));
    fs::write(file, POLICY.replace("system.debug", "system.schedule")).unwrap();
    assert_eq!(check().0.trim(), "[]");
}

#[test]
fn suppression_targets_require_the_right_prefix_and_rule() {
    let cfg = config(&format!("select = ['xpath']\n{POLICY}"));
    let ws = Workspace::new(cfg).unwrap();
    for (item, hidden) in [
        ("other.NoDebug", false),
        ("PMD.Other", false),
        ("other:NoDebug", false),
        ("aplint:Other", false),
        ("aplint:NoDebug", true),
        ("PMD.NoDebug", true),
    ] {
        let src =
            format!("@SuppressWarnings('{item}') class C {{void f() {{ System.debug(1); }} }}");
        assert_eq!(
            ws.linter().lint("Test.cls", &src).is_empty(),
            hidden,
            "{item}"
        );
    }
}

fn predicate_config(predicate: &str) -> Result<Config, anyhow::Error> {
    let expression = format!("//MethodCallExpression[{predicate}]");
    Config::parse(
        &format!(
            "select=['Calls']\n[[xpath]]\nname='Calls'\nmessage='Review'\nexpression={expression:?}"
        ),
        Path::new("."),
    )
}

fn calls(predicate: &str) -> Vec<usize> {
    let ws = Workspace::new(predicate_config(predicate).unwrap()).unwrap();
    let source = "class Example { void f() {
        debug();
        System.DeBuG(/*not an argument*/ 1);
        System.assertEquals(1, 2);
        helper.publish('and or', true, 3);
    }}";
    ws.linter()
        .lint("C.cls", source)
        .into_iter()
        .map(|d| d.line)
        .collect()
}

#[test]
fn method_predicates_preserve_case_precedence_and_grouping() {
    for (predicate, expected) in [
        (
            "starts-with(lower-case(@FullMethodName), 'system.')",
            vec![3, 4],
        ),
        ("contains(@MethodName, 'sert')", vec![4]),
        ("ends-with(@FullMethodName, 'DeBuG')", vec![3]),
        ("not(ends-with(lower-case(@MethodName), 'bug'))", vec![4, 5]),
        ("@MethodName != 'debug'", vec![3, 4, 5]),
        (
            "lower-case(@MethodName) = ('debug', 'publish')",
            vec![2, 3, 5],
        ),
        (
            "@MethodName='debug' or @MethodName='DeBuG' and count(*)=1",
            vec![2],
        ),
        (
            "(@MethodName='debug' or @MethodName='DeBuG') and count(*)=2",
            vec![3],
        ),
        (
            "@MethodName='debug' or @MethodName='publish' or @MethodName='assertEquals'",
            vec![2, 4, 5],
        ),
        (
            "count(*)>1 and count(*)<5 and not(@MethodName='assertEquals')",
            vec![3, 5],
        ),
        (
            "starts-with(@FullMethodName,'System.')][count(*)=2",
            vec![3],
        ),
        (
            "@MethodName = ('can''t', 'and or []', \"a\"\"b\", 'publish')",
            vec![5],
        ),
    ] {
        assert_eq!(calls(predicate), expected, "{predicate}");
    }
}

#[test]
fn input_count_excludes_comments_and_child_count_includes_receiver() {
    for (predicate, expected) in [
        ("@InputParametersSize = 0", vec![2]),
        ("@InputParametersSize != 2", vec![2, 3, 5]),
        ("@InputParametersSize <= 1", vec![2, 3]),
        ("@InputParametersSize >= 2", vec![4, 5]),
        ("count(*) < 3", vec![2, 3]),
        ("count(*) > 3", vec![5]),
        ("count(*) = 1", vec![2]),
        ("count(*) = 2", vec![3]),
    ] {
        assert_eq!(calls(predicate), expected, "{predicate}");
    }
}

#[test]
fn reject_partial_predicates_and_bound_only_nested_groups() {
    for predicate in [
        "",
        "count(*)",
        "count(*)=1.5",
        "count(*) == 2",
        "count(//Method)>0",
        "@InputParametersSize='2'",
        "@InputParametersSize > -1",
        "not(@MethodName='x'",
        "@MethodName='x' or",
        "and @MethodName='x'",
        "@MethodName='x'][ancestor::UserClass",
        "@MethodName='unterminated",
        "@MethodName=debug",
        "@MethodName='x' !",
        "@MethodName=()",
        "@MethodName=('x',)",
        "lower-case(@Name)='x'",
        "contains(@MethodName, @FullMethodName)",
        "ends-with(@MethodName,'x','y')",
        "matches(@FullMethodName,'x')",
        "not()",
        "@MethodName = 'x' and $strict",
        "@MethodName != ('x','y')",
    ] {
        assert!(predicate_config(predicate).is_err(), "{predicate}");
    }
    let nest = |n| format!("{}count(*)=1{}", "not(".repeat(n), ")".repeat(n));
    assert_eq!(calls(&nest(16)), [2]);
    assert!(predicate_config(&nest(17)).is_err());
    let flat = vec!["count(*)=1"; 100].join(" or ");
    assert_eq!(calls(&flat), [2]);
}
