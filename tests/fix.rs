use aplint::{Workspace, config::Config};
use std::{fs, path::Path, process::Command};

fn cli(root: &Path, args: &[&str], status: i32) -> String {
    let out = Command::new(env!("CARGO_BIN_EXE_aplint"))
        .current_dir(root)
        .args(args)
        .output()
        .unwrap();
    assert_eq!(out.status.code(), Some(status), "{out:?}");
    String::from_utf8(out.stdout).unwrap()
}

const RULES: &str = "AL212,AL901";

#[test]
fn preview_apply_and_repeat() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    let path = root.join("X.cls");
    let src = "@istest(SeeAllData=false) private class X {  \r\n    @testvisible static Integer i; \t\r\n}  ";
    let want =
        "@IsTest(SeeAllData=false) private class X {\r\n    @TestVisible static Integer i;\r\n}";
    fs::write(&path, src).unwrap();
    let preview = ["check", "X.cls", "--isolated", "--select", RULES, "--diff"];
    let patch = cli(root, &preview, 1);
    assert!(patch.starts_with("--- a/X.cls\n+++ b/X.cls\n"));
    assert!(patch.contains("-@istest(SeeAllData=false)"));
    assert!(patch.contains("+@IsTest(SeeAllData=false)"));
    assert_eq!(fs::read_to_string(&path).unwrap(), src);
    assert_eq!(
        cli(
            root,
            &[
                "check",
                "X.cls",
                "--isolated",
                "--select",
                RULES,
                "--diff",
                "--exit-zero"
            ],
            0
        ),
        patch
    );
    let fix = [
        "check",
        "X.cls",
        "--isolated",
        "--select",
        RULES,
        "--fix",
        "--format",
        "json",
    ];
    assert_eq!(cli(root, &fix, 0).trim(), "[]");
    assert_eq!(fs::read_to_string(&path).unwrap(), want);
    assert!(cli(root, &preview, 0).is_empty());
    cli(root, &fix, 0);
    assert_eq!(fs::read_to_string(&path).unwrap(), want);
}

#[test]
fn preserves_comments_strings_and_suppressions() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    let path = root.join("X.cls");
    let src = "\u{feff}class X {\n// @future  \n/* doc  \n*/\nString s = '?  ';  \n\n\n// aplint-disable-next-line AL212\n@future static void m() {}  \n}  \n";
    fs::write(&path, src).unwrap();
    let output = cli(
        root,
        &[
            "check",
            ".",
            "--fix",
            "--select",
            RULES,
            "--isolated",
            "--format",
            "json",
        ],
        1,
    );
    let want = src
        .replace("\n\n\n", "\n\n")
        .replace(";  \n", ";\n")
        .replace("{}  \n}  \n", "{}\n}\n");
    assert_eq!(fs::read_to_string(&path).unwrap(), want);
    let remaining: Vec<serde_json::Value> = serde_json::from_str(&output).unwrap();
    assert_eq!(remaining.len(), 2);
    assert!(remaining.iter().all(|d| d["code"] == "AL901"));
    assert!(
        cli(
            root,
            &["check", ".", "--diff", "--select", RULES, "--isolated"],
            0
        )
        .is_empty()
    );
}

#[test]
fn rejected_edits_and_stale_sources() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    let file = root.join("X.cls");
    let ws = Workspace::new(Config::parse("select=['AL901','AL212']", root).unwrap()).unwrap();
    fs::write(&file, "class X {  \n").unwrap();
    assert!(ws.plan_fixes(&[root], None).unwrap().1.is_empty());
    let src = "class X { /* ? */ @testvisible static Integer a; @testvisible static Integer b; }";
    fs::write(&file, src).unwrap();
    let (_, plans) = ws.plan_fixes(&[root, &file], None).unwrap();
    assert_eq!(plans.len(), 1);
    assert_eq!(plans[0].path(), file);
    assert_eq!(
        plans[0].updated(),
        src.replace("testvisible", "TestVisible")
    );
    fs::write(&file, "class X {}").unwrap();
    assert!(
        plans[0]
            .apply()
            .unwrap_err()
            .to_string()
            .contains("changed")
    );
    assert_eq!(fs::read_to_string(file).unwrap(), "class X {}");
    assert!(ws.plan_fixes(&[root.join("missing")], None).is_err());
}

#[test]
fn baseline_selection_manifest_and_ignores() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    let src = "@istest class X {}  \n";
    let file = root.join("X.cls");
    fs::write(&file, src).unwrap();
    fs::write(root.join("Y.cls"), src).unwrap();
    fs::write(
        root.join("package.xml"),
        "<Package><types><members>X</members><name>ApexClass</name></types></Package>",
    )
    .unwrap();
    fs::write(
        root.join("aplint.toml"),
        "select=['AL212','AL901']\n[per-file-ignores]\n'X.cls'=['AL901']",
    )
    .unwrap();
    cli(
        root,
        &["check", ".", "--generate-baseline", "known.json"],
        0,
    );
    cli(
        root,
        &["check", ".", "--baseline", "known.json", "--fix"],
        0,
    );
    assert_eq!(fs::read_to_string(&file).unwrap(), src);
    cli(
        root,
        &["check", ".", "--manifest", "package.xml", "--fix"],
        0,
    );
    assert_eq!(fs::read_to_string(&file).unwrap(), "@IsTest class X {}  \n");
    assert_eq!(fs::read_to_string(root.join("Y.cls")).unwrap(), src);
    cli(root, &["check", "Y.cls", "--select", "AL901", "--fix"], 0);
    assert_eq!(
        fs::read_to_string(root.join("Y.cls")).unwrap(),
        "@istest class X {}\n"
    );
}

#[test]
fn custom_rules_can_block_a_change_but_are_never_fixable() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    fs::write(
        root.join("aplint.toml"),
        r#"select=['AL901','AL212','Canonical','AL401']
[[regex]]
name='Canonical'
pattern='@IsTest'
message='Review'
files=['*.cls']
"#,
    )
    .unwrap();
    let file = root.join("X.cls");
    let src = "@istest class X {}   \n";
    fs::write(&file, src).unwrap();
    cli(root, &["check", ".", "--fix"], 1);
    assert_eq!(fs::read_to_string(file).unwrap(), src);
    let rules: Vec<serde_json::Value> =
        serde_json::from_str(&cli(root, &["rules", "--fixable", "--format", "json"], 0)).unwrap();
    assert_eq!(
        rules
            .iter()
            .map(|r| r["code"].as_str().unwrap())
            .collect::<Vec<_>>(),
        ["AL212", "AL901"]
    );
    assert!(cli(root, &["rules", "--fixable", "--ignore", RULES], 0).is_empty());
    for args in [
        vec!["check", "--fix", "--diff"],
        vec!["check", "--fix", "--generate-baseline"],
        vec!["check", "--diff", "--generate-baseline"],
        vec!["check", "--diff", "--format", "json"],
    ] {
        cli(root, &args, 2);
    }
}

#[test]
fn baseline_miss_cancels_an_edit_on_the_same_line() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    let file = root.join("X.cls");
    let src = "@istest class X {}  \n";
    fs::write(&file, src).unwrap();
    cli(
        root,
        &[
            "check",
            ".",
            "--isolated",
            "--select",
            "AL901",
            "--generate-baseline",
            "old.json",
        ],
        0,
    );
    cli(
        root,
        &[
            "check",
            ".",
            "--isolated",
            "--select",
            RULES,
            "--baseline",
            "old.json",
            "--fix",
        ],
        1,
    );
    assert_eq!(fs::read_to_string(file).unwrap(), src);
}

#[test]
fn protected_lines_and_ignored_whitespace_stay_byte_identical() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    let file = root.join("X.cls");
    let src = "class X {  \n\n \t\n// aplint-disable-next-line AL901\nInteger i;  \n}  \n";
    fs::write(&file, src).unwrap();
    let ws = Workspace::new(Config::parse("select=['AL901']", root).unwrap()).unwrap();
    let (_, plans) = ws.plan_fixes(&[root], None).unwrap();
    assert_eq!(
        plans[0].updated(),
        "class X {\n\n// aplint-disable-next-line AL901\nInteger i;  \n}\n"
    );
    let mut permissions = file.metadata().unwrap().permissions();
    let original = permissions.clone();
    permissions.set_readonly(true);
    fs::set_permissions(&file, permissions).unwrap();
    let result = plans[0].apply();
    fs::set_permissions(&file, original).unwrap();
    assert!(result.is_err());
    assert_eq!(fs::read_to_string(file).unwrap(), src);
}

#[cfg(unix)]
#[test]
fn skip_symbolic_links_and_preserve_permissions() {
    use std::os::unix::fs::{PermissionsExt, symlink};
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    let file = root.join("X.cls");
    let link = root.join("Link.cls");
    fs::write(&file, "class X {}  ").unwrap();
    fs::set_permissions(&file, fs::Permissions::from_mode(0o640)).unwrap();
    symlink(&file, &link).unwrap();
    let ws = Workspace::new(Config::parse("select=['AL901']", root).unwrap()).unwrap();
    assert!(ws.plan_fixes(&[&link], None).unwrap().1.is_empty());
    ws.plan_fixes(&[&file], None).unwrap().1[0].apply().unwrap();
    assert_eq!(fs::read_to_string(link).unwrap(), "class X {}");
    assert_eq!(file.metadata().unwrap().permissions().mode() & 0o777, 0o640);
}

const BRACES: &str = "AL203,AL204,AL205,AL206";

#[test]
fn wraps_each_selected_branch_once_and_preserves_else_binding() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    let file = root.join("X.cls");
    let src = "class X { void m() {\r\n    if (a) if (b) run(); else skip(); // keep\r\n    if (c) f(); else if (d) g(); else h();\r\n} }";
    let want = "class X { void m() {\r\n    if (a) { if (b) { run(); } else { skip(); } } // keep\r\n    if (c) { f(); } else if (d) { g(); } else { h(); }\r\n} }";
    fs::write(&file, src).unwrap();
    let preview = ["check", ".", "--isolated", "--select", BRACES, "--diff"];
    let patch = cli(root, &preview, 1);
    assert!(patch.contains("+    if (a) { if (b) { run(); } else { skip(); } } // keep"));
    assert_eq!(fs::read_to_string(&file).unwrap(), src);
    cli(
        root,
        &["check", ".", "--isolated", "--select", BRACES, "--fix"],
        0,
    );
    assert_eq!(fs::read_to_string(&file).unwrap(), want);
    assert!(cli(root, &preview, 0).is_empty());
    let json = cli(
        root,
        &["rules", "--isolated", "--fixable", "--format", "json"],
        0,
    );
    let rules: Vec<serde_json::Value> = serde_json::from_str(&json).unwrap();
    assert_eq!(
        rules
            .iter()
            .map(|r| r["code"].as_str().unwrap())
            .collect::<Vec<_>>(),
        [
            "AL103", "AL108", "AL203", "AL204", "AL205", "AL206", "AL207", "AL212", "AL901",
            "AL902"
        ]
    );
}

#[test]
fn nested_loop_endpoints_coexist_with_other_fixes() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    let file = root.join("X.cls");
    let src = "@istest class X {\nstatic void m() {\nfor (Integer i=0;i<n;i++) while (ok) if (b) go();  \nfor (Account a : accs)\n    update a;\nwhile (a) break;\nfor (;;) continue;\nif (b) return; else throw new E();\n}\n}\n";
    let want = "@IsTest class X {\nstatic void m() {\nfor (Integer i=0;i<n;i++) { while (ok) { if (b) { go(); } } }\nfor (Account a : accs)\n    { update a; }\nwhile (a) { break; }\nfor (;;) { continue; }\nif (b) { return; } else { throw new E(); }\n}\n}\n";
    fs::write(&file, src).unwrap();
    let selected = format!("{BRACES},{RULES}");
    cli(
        root,
        &["check", ".", "--isolated", "--select", &selected, "--fix"],
        0,
    );
    assert_eq!(fs::read_to_string(&file).unwrap(), want);
    assert!(
        cli(
            root,
            &["check", ".", "--isolated", "--select", &selected, "--diff"],
            0
        )
        .is_empty()
    );
}

#[test]
fn only_wrap_eligible_unsuppressed_statements() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    let file = root.join("X.cls");
    let src = "class X { void m() {\nif (a) ;\nwhile (a) ;\nfor (;;) ;\nif (b) Integer v = 3;\nif (a) /* why */ f();\nwhile (b) // why\n    go();\n// aplint-disable-next-line AL203, AL204\nif (a) skip();\n// aplint-disable-next-line AL203\nif (a) wrap();\n} }";
    fs::write(&file, src).unwrap();
    cli(
        root,
        &["check", ".", "--isolated", "--select", BRACES, "--fix"],
        1,
    );
    assert_eq!(
        fs::read_to_string(&file).unwrap(),
        src.replace("wrap();", "{ wrap(); }")
    );
    assert!(
        cli(
            root,
            &["check", ".", "--isolated", "--select", BRACES, "--diff"],
            0
        )
        .is_empty()
    );
}

#[test]
fn individual_selectors_and_shifted_diagnostics() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    let file = root.join("X.cls");
    let src = "class X { void m() { if (a) f(); else g(); } }";
    for (rule, want) in [
        ("AL203", "if (a) { f(); } else g();"),
        ("AL204", "if (a) { f(); } else { g(); }"),
    ] {
        fs::write(&file, src).unwrap();
        cli(
            root,
            &["check", ".", "--isolated", "--select", rule, "--fix"],
            0,
        );
        assert!(fs::read_to_string(&file).unwrap().contains(want));
    }
    let text = "class X { void m() { String s = '\u{1f680}'; if (a) work();next(); } }";
    fs::write(&file, text).unwrap();
    let config = Config::parse(
        r#"select=['AL203','Calls']
[[regex]]
name='Calls'
# The semicolon stays put relative to work while the closing brace shifts next.
pattern='work|;|next'
message='Review call'
files=['*.cls']
"#,
        root,
    )
    .unwrap();
    let ws = Workspace::new(config).unwrap();
    let (_, changes) = ws.plan_fixes(&[root], None).unwrap();
    assert_eq!(changes[0].updated(), text.replace("work();", "{ work(); }"));
}

#[test]
fn migrate_test_methods_and_split_locals() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    let file = root.join("X.cls");
    let src = "@IsTest class X {\r\n private STATIC TestMethod void checkIt() {\r\n\tMap<String, Integer> a = make(1, 2), b = a,c ;\r\n }\r\n testmethod static void other() {}\r\n}";
    let want = src
        .replace("private STATIC TestMethod", "@IsTest private STATIC")
        .replace("testmethod static", "@IsTest static")
        .replace(
            ", b = a,c",
            ";\r\n\tMap<String, Integer> b = a;\r\n\tMap<String, Integer> c",
        );
    fs::write(&file, src).unwrap();
    let args = |mode, status| {
        cli(
            root,
            &["check", ".", "--isolated", "--select", "AL103,AL207", mode],
            status,
        )
    };
    assert!(args("--diff", 1).contains("+ @IsTest private STATIC"));
    assert_eq!(fs::read_to_string(&file).unwrap(), src);
    args("--fix", 0);
    assert_eq!(fs::read_to_string(&file).unwrap(), want);
    assert!(args("--diff", 0).is_empty());
}

#[test]
fn leave_ambiguous_methods_and_declarations_alone() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    let src = r#"@IsTest class X {
 Integer a,b;
 @IsTest static testMethod void duplicate() {}
 testMethod void instance() {}
 static testMethod Integer invalid() { return 1; }
 static testMethod void args(Integer arg) {}
 static /* keep */ testMethod void note() {}
 static testMethod /* keep */ void note2() {}
 // aplint-disable-next-line AL103
 static testMethod void suppressed() {}
 void f(){
  final Integer a,b;
  Integer c, /* keep */ d;
  Integer e,f; // keep
  run(); Integer m,n;
  Integer g,h,
    i;
  // aplint-disable-next-line AL207
  Integer j,k;
  for(Integer x=0,y=1;x<y;x++) {}
 }
}"#;
    fs::write(root.join("X.cls"), src).unwrap();
    assert!(
        cli(
            root,
            &[
                "check",
                ".",
                "--isolated",
                "--select",
                "AL103,AL207",
                "--diff"
            ],
            0
        )
        .is_empty()
    );
}

#[test]
fn keep_findings_across_new_lines_and_changed_columns() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    let src = "@IsTest class X {\n static testMethod void checkIt() {\n  String a = '\u{1f680}', b = call(), c = call();\n  call();\n }\n}";
    fs::write(root.join("X.cls"), src).unwrap();
    let ws = Workspace::new(
        Config::parse(
            r#"select=['AL103','AL207','Calls']
[[regex]]
name='Calls'
pattern='checkIt|call'
message='Review call'
files=['*.cls']
"#,
            root,
        )
        .unwrap(),
    )
    .unwrap();
    let (_, changes) = ws.plan_fixes(&[root], None).unwrap();
    assert_eq!(
        changes[0].updated(),
        src.replace("static testMethod", "@IsTest static")
            .replace(", ", ";\n  String ")
    );
}

#[test]
fn whitespace_preview_write_and_repeat() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    let file = root.join("X.cls");
    let src = "class X {\r\n\r\n \t\r\n\r\n \t void f() {  \r\n\t  \tInteger a, b;\t\r\n \t }\r\n}\r\n\r\n\r\n";
    let want = "class X {\r\n\r\n     void f() {\r\n        Integer a;\r\n        Integer b;\r\n     }\r\n}\r\n\r\n";
    fs::write(&file, src).unwrap();
    fs::write(root.join("aplint.toml"),"select=['AL901','AL902','AL207']\n[rules.NoMixedIndentation]\nindentStyle='spaces'\ntabWidth=4").unwrap();
    assert!(cli(root, &["check", ".", "--diff"], 1).contains("+        Integer b;"));
    assert_eq!(fs::read_to_string(&file).unwrap(), src);
    cli(root, &["check", ".", "--fix"], 0);
    assert_eq!(fs::read_to_string(&file).unwrap(), want);
    assert!(cli(root, &["check", ".", "--diff"], 0).is_empty());
}

#[test]
fn tab_policy_requires_exact_alignment_and_respects_suppression() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    let src = "class X {\n  \tInteger a;\n\t Integer b;\n\t  Integer c;\n// aplint-disable-next-line AL902\n \tInteger d;\n \t// keep\n\t \n}";
    fs::write(root.join("X.cls"), src).unwrap();
    let plan = |opts: &str| {
        let config = Config::parse(&format!("select=['AL902']\n{opts}"), root).unwrap();
        Workspace::new(config)
            .unwrap()
            .plan_fixes(&[root], None)
            .unwrap()
            .1
    };
    assert!(plan("").is_empty());
    assert!(plan("[rules.AL902]\nseverity='error'").is_empty());
    let plans = plan("[rules.AL902]\nindentStyle='tabs'\ntabWidth=2");
    assert_eq!(
        plans[0].updated(),
        src.replace("  \tInteger a", "\t\tInteger a")
            .replace("\t  Integer c", "\t\tInteger c")
    );
    for opts in [
        "indentStyle='spaces'",
        "tabWidth=4",
        "indentStyle='spaces'\ntabWidth=0",
        "indentStyle='other'\ntabWidth=4",
    ] {
        assert!(Config::parse(&format!("[rules.AL902]\n{opts}"), root).is_err());
    }
}

#[test]
fn remove_only_reported_blank_lines_and_preserve_later_diagnostics() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    let src = "class X {\n/* note\n\n\n \tkeep\n*/\n\n\n\n \tInteger x;\n}\n\n \t";
    fs::write(root.join("X.cls"), src).unwrap();
    let config = Config::parse("select=['AL901','AL902']", root).unwrap();
    let (_, plans) = Workspace::new(config)
        .unwrap()
        .plan_fixes(&[root], None)
        .unwrap();
    assert_eq!(plans[0].updated(), src.replace("*/\n\n\n\n", "*/\n\n"));
}

#[test]
fn protect_multiline_literal_through_its_closing_quote() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    let src = "class X {\n String s = 'start  \n\n\n \tend';\n \tString t = 'ok';  \n}";
    fs::write(root.join("X.cls"), src).unwrap();
    let config = Config::parse(
        "select=['AL901','AL902']\n[rules.AL902]\nindentStyle='spaces'\ntabWidth=4",
        root,
    )
    .unwrap();
    let (_, plans) = Workspace::new(config)
        .unwrap()
        .plan_fixes(&[root], None)
        .unwrap();
    assert_eq!(
        plans[0].updated(),
        src.replace(" \tString t", "    String t")
            .replace(";  \n", ";\n")
    );
}

#[test]
fn remove_only_unused_standalone_locals() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    let path = root.join("X.cls");
    let src = "class X {\r\n void f() {\r\n \tInteger dead;  \r\n  Map<String, List<Id>> other;\r\n  Integer used;\r\n  if (ready) useIt(USED);\r\n  Integer initialized = call();\r\n }\r\n}";
    let want = src.replace(
        " \tInteger dead;  \r\n  Map<String, List<Id>> other;\r\n",
        "",
    );
    fs::write(&path, src).unwrap();
    let run = |mode, status| {
        cli(
            root,
            &[
                "check",
                ".",
                "--isolated",
                "--select",
                "AL108,AL901,AL902",
                mode,
            ],
            status,
        )
    };
    let diff = run("--diff", 1);
    assert!(diff.contains("-  Map<String, List<Id>> other;"));
    assert_eq!(fs::read_to_string(&path).unwrap(), src);
    run("--fix", 1);
    assert_eq!(fs::read_to_string(&path).unwrap(), want);
    assert!(run("--diff", 0).is_empty());
}

#[test]
fn leave_ambiguous_unused_locals_and_dynamic_binds_alone() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    let src = r#"class X {
 void f() {
  Integer a = 1;
  Integer b = null;
  Integer c = call();
  Integer d, e;
  Integer f1 = call(), f2;
  final Integer g;
  Integer h; run();
  Integer i; // keep
  Integer /* note */ j;
  Integer
   k;
  for (Integer l; ready; step()) {}
  // keep this note
  Integer m;
  // aplint-disable-next-line AL108
  Integer n;
 }
 void dynamicBind(String soql) {
  Id candidate;
  Database.QUERY(soql);
 }
 void staticBind() {
  Id accountId;
  List<Account> accounts = [SELECT Id FROM Account WHERE Id = :accountId];
  update accounts;
 }
}"#;
    fs::write(root.join("X.cls"), src).unwrap();
    let ws = Workspace::new(Config::parse("select=['AL108','AL207']", root).unwrap()).unwrap();
    let (diags, plans) = ws.plan_fixes(&[root], None).unwrap();
    assert!(
        diags
            .diagnostics
            .iter()
            .any(|d| d.message.contains("'candidate'"))
    );
    assert!(diags.diagnostics.iter().any(|d| d.message.contains("'m'")));
    assert!(plans.is_empty(), "{plans:?}");
}

#[test]
fn unused_local_respects_selection_and_suppression() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    let src = "class X {\n void f() {\n  Integer gone;\n  // aplint-disable-next-line AL108\n  Integer keep;\n  Integer x, y;\n }\n}\n";
    fs::write(root.join("X.cls"), src).unwrap();
    for (code, expected) in [
        ("AL108", src.replace("  Integer gone;\n", "")),
        ("AL207", src.replace("x, y;", "x;\n  Integer y;")),
    ] {
        let ws =
            Workspace::new(Config::parse(&format!("select=['{code}']"), root).unwrap()).unwrap();
        let (_, plans) = ws.plan_fixes(&[root], None).unwrap();
        assert_eq!(plans[0].updated(), expected);
    }
}

#[test]
fn keep_locals_when_removal_would_introduce_an_empty_block_finding() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    let src = "class X {\n void f() {\n  Integer a;\n  Integer b;\n }\n}";
    fs::write(root.join("X.cls"), src).unwrap();
    let ws = Workspace::new(Config::parse("select=['AL108','AL413']", root).unwrap()).unwrap();
    let (result, plans) = ws.plan_fixes(&[root], None).unwrap();
    assert_eq!(result.diagnostics.len(), 2);
    assert!(plans.is_empty());
}
