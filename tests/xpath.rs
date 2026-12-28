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
    assert_eq!(text.custom_rules()[0].category(), "regex");
    let xpath = Workspace::with_selectors(cfg.clone(), &["xpath".into()], &[]).unwrap();
    assert_eq!(xpath.custom_rules().len(), 1);
    assert_eq!(xpath.custom_rules()[0].name, "NoDebug");
    assert_eq!(xpath.custom_rules()[0].category(), "xpath");
    let ignored = Workspace::with_selectors(cfg, &[], &["xpath".into()]).unwrap();
    assert!(ignored.custom_rules().is_empty());
}

#[test]
fn rejects_unknown_syntax_and_collisions() {
    for expr in [
        "",
        "//UnknownNode",
        "//Method[following-sibling::Method[preceding-sibling::Method]]",
        "//Method[following-sibling::Method[2]]",
        "//Method[following-sibling::ReturnStatement]",
        "//UserClass[count(*)=0]",
        "//Method[count(*)=1]",
        "//UserTrigger/Other",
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
        "@MethodName='x'][ancestor::UserTrigger",
        "@MethodName='unterminated",
        "@MethodName=debug",
        "@MethodName='x' !",
        "@MethodName=()",
        "@MethodName=('x',)",
        "lower-case(@Name)='x'",
        "contains(@MethodName, @FullMethodName)",
        "ends-with(@MethodName,'x','y')",
        "matches(@FullMethodName,'x','m')",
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

const DECLARATIONS: &str = "@isTest
public with sharing class Example {
    @TESTSETUP static void setup() { seed(); }
    @isTest static void testRun() { record(); }
    static testMethod void legacy() { old(); }
    @AuraEnabled public static void serve() { query(); }
    private class Inner {
        void nested() { record(); }
    }
    static { init(); }
    Example() { construct(); }
    String value = load();
}";

fn context_hits(expr: &str, source: &str) -> Vec<(usize, usize)> {
    let cfg = config(&format!(
        "select=['Policy']\n[[xpath]]\nname='Policy'\nmessage='Check'\nexpression={expr:?}"
    ));
    let ws = Workspace::new(cfg).unwrap();
    ws.linter()
        .lint("Example.cls", source)
        .iter()
        .map(|d| (d.line, d.column))
        .collect()
}

#[test]
fn ancestor_predicates_bind_to_the_same_declaration() {
    for (predicate, lines) in [
        (
            "ancestor::UserClass[@SimpleName='Example']",
            vec![3, 4, 5, 6, 8, 10, 11, 12],
        ),
        ("ancestor::UserClass[1][@Nested=true()]", vec![8]),
        (
            "ancestor::UserClass[1][@SimpleName='Example']",
            vec![3, 4, 5, 6, 10, 11, 12],
        ),
        (
            "ancestor::UserClass[@SimpleName='Example'][@Nested=true()]",
            vec![],
        ),
        (
            "ancestor::UserClass[not(ancestor::UserClass)][lower-case(@SimpleName)='example']",
            vec![3, 4, 5, 6, 8, 10, 11, 12],
        ),
        (
            "ancestor::Method[@Image='serve']/ModifierNode/Annotation[@Name='AuraEnabled']",
            vec![6],
        ),
        (
            "ancestor::Method[ModifierNode[@Static=true() and @Test=true()]]",
            vec![4, 5],
        ),
        (
            "ancestor::Method/ModifierNode[@TestOrTestSetup=true()]",
            vec![3, 4, 5],
        ),
        (
            "ancestor::Method/ModifierNode[@DeprecatedTestMethod=true()]",
            vec![5],
        ),
        (
            "ancestor::Method/ModifierNode/Annotation[@RawName='isTest' and @Image='IsTest']",
            vec![4],
        ),
        (
            "ancestor::Method[ModifierNode/Annotation[lower-case(@RawName)='testsetup']]",
            vec![3],
        ),
        ("ancestor::Method[@Constructor=true()]", vec![11]),
        (
            "ancestor::Method[@StaticInitializer=true() and ModifierNode[@Static=true()]]",
            vec![10],
        ),
        ("not(ancestor::Method)", vec![12]),
    ] {
        let expr = format!("//MethodCallExpression[{predicate}]");
        let rows: Vec<_> = context_hits(&expr, DECLARATIONS)
            .iter()
            .map(|p| p.0)
            .collect();
        assert_eq!(rows, lines, "{expr}");
    }
}

#[test]
fn class_rules_report_the_class_keyword_and_match_only_direct_children() {
    assert_eq!(
        context_hits("//UserClass", DECLARATIONS),
        [(2, 21), (7, 13)]
    );
    for expr in [
        "//UserClass[./ModifierNode/Annotation[@Name='IsTest']][ModifierNode[@WithSharing=true() and @Public=true()]]",
        "//UserClass[Method/ModifierNode/Annotation[lower-case(@Name)='auraenabled']]",
        "//UserClass[Method[ModifierNode[@Test=true()]] and not(ends-with(@Image,'_Test'))]",
        "//UserClass[ModifierNode[@Private!=true()]]",
    ] {
        assert_eq!(context_hits(expr, DECLARATIONS), [(2, 21)], "{expr}");
    }
    assert_eq!(
        context_hits(
            "//UserClass[ModifierNode[@Private=true()]][ancestor::UserClass]",
            DECLARATIONS
        ),
        [(7, 13)]
    );
    assert!(
        context_hits(
            "//UserClass[Method[@Image='serve'][ModifierNode[@Test=true()]]]",
            DECLARATIONS
        )
        .is_empty()
    );
    assert!(context_hits("//UserClass", "@SuppressWarnings('PMD.Policy') class C {}").is_empty());
    assert_eq!(
        context_hits(
            "//UserClass[ModifierNode[@Global=false()]]",
            "class A { class B {} }"
        ),
        [(1, 1), (1, 11)]
    );
    assert_eq!(
        context_hits("//UserClass[Method]", "class A { class B {void work(){}} }"),
        [(1, 11)]
    );
}

#[test]
fn attribute_and_path_validation_depends_on_context() {
    for expr in [
        "//UserClass[@MethodName='x']",
        "//UserClass[count(*)=1]",
        "//UserClass/Method",
        "//UserClass[ModifierNode[@Missing=true()]]",
        "//UserClass[@Nested='true']",
        "//UserClass[ModifierNode[@Public]]",
        "//UserClass[ModifierNode[@Static=true]]",
        "//UserClass[ModifierNode[@Test > false()]]",
        "//UserClass[Annotation]",
        "//MethodCallExpression[ancestor::UserClass[2]]",
        "//MethodCallExpression[ancestor::Method[@InputParametersSize=0]]",
        "//MethodCallExpression[ancestor::Method/ModifierNode/Annotation[@MethodName='x']]",
        "//MethodCallExpression[ancestor::UserClass[Method]]",
        "//MethodCallExpression[ancestor::UserClass[ancestor::UserClass[@Nested=true()]]]",
    ] {
        let src = format!("[[xpath]]\nname='Policy'\nmessage='Check'\nexpression={expr:?}");
        assert!(Config::parse(&src, Path::new(".")).is_err(), "{expr}");
    }
}

#[test]
fn accessors_inherit_property_modifiers_only_without_explicit_modifiers() {
    let source = "class C {
        public static String Value {
            get { return load(); }
            private set { save(); }
        }
    }";
    for (flags, line) in [
        ("@Static=true() and @Public=true()", 3),
        ("@Private=true() and @Static=false()", 4),
    ] {
        let expr = format!(
            "//MethodCallExpression[ancestor::Method[@Image='__sfdc_Value']/ModifierNode[{flags}]]"
        );
        let hits = context_hits(&expr, source);
        assert_eq!(hits.len(), 1);
        assert_eq!(hits[0].0, line);
    }
}

#[test]
fn class_and_method_flags_are_scoped() {
    for (declaration, flag) in [
        (
            "global virtual without sharing",
            "@Virtual=true() and @Global=true() and @WithoutSharing=true()",
        ),
        (
            "public abstract inherited sharing",
            "@Abstract=true() and @InheritedSharing=true()",
        ),
    ] {
        let expr = format!("//UserClass[ModifierNode[{flag}]]");
        assert_eq!(
            context_hits(&expr, &format!("{declaration} class C {{}}")).len(),
            1
        );
        assert!(context_hits(&expr, "class C {}").is_empty());
    }
    let expr = "//MethodCallExpression[ancestor::Method/ModifierNode[@Protected=true() and @Override=true()]]";
    let src =
        "class C extends Base { protected override void run(){ log(); } void f(){ skip(); } }";
    assert_eq!(context_hits(expr, src).len(), 1);
    let expr = "//MethodCallExpression[ancestor::Method/ModifierNode[@Static=true()]]";
    assert_eq!(
        context_hits(expr, DECLARATIONS)
            .iter()
            .map(|p| p.0)
            .collect::<Vec<_>>(),
        [3, 4, 5, 6, 10]
    );
    let trigger = "trigger Run on Account(before insert) { run(); }";
    assert_eq!(
        context_hits(
            "//MethodCallExpression[ancestor::Method[@Image='invoke']]",
            trigger
        )
        .len(),
        1
    );
}

#[test]
fn navigation_and_grouping_share_a_nesting_budget() {
    for (path, depth) in [
        ("ancestor::UserClass[@Nested=false()]", 15),
        ("ancestor::UserClass[not(@Nested=true())]", 14),
        ("ancestor::Method/ModifierNode/Annotation", 13),
    ] {
        let nested = |n| format!("{}{}{}", "(".repeat(n), path, ")".repeat(n));
        assert!(predicate_config(&nested(depth)).is_ok());
        assert!(predicate_config(&nested(depth + 1)).is_err());
    }
    assert!(predicate_config("ancestor::UserClass[ancestor::Method]").is_err());
}

#[test]
fn method_locations_and_sibling_order() {
    let source = "class C {
 public C(){}
 @isTest static void testOne(){}
 // gap
 Integer x;
 void middle(){}
 class Inner {void nested(){}}
 Integer last(){if(x==0)return 1;return 2;}
}";
    for (filter, hits) in [
        ("@Constructor=true()", vec![(2, 9)]),
        (
            "descendant::ModifierNode/Annotation[@Image='IsTest']",
            vec![(3, 17)],
        ),
        (
            "preceding-sibling::Method[1][@Image='testOne']",
            vec![(6, 2)],
        ),
        (
            "preceding-sibling::Method[@Image='testOne']",
            vec![(6, 2), (8, 2)],
        ),
        ("following-sibling::Method[1][@Image='last']", vec![(6, 2)]),
        (
            "following-sibling::Method[@Image='last']",
            vec![(2, 9), (3, 17), (6, 2)],
        ),
        ("count(.//ReturnStatement)>1", vec![(8, 2)]),
    ] {
        assert_eq!(
            context_hits(&format!("//Method[{filter}]"), source),
            hits,
            "{filter}"
        );
    }
    assert!(context_hits("//UserTrigger/Method", source).is_empty());
}

#[test]
fn trigger_local_methods_precede_invoke() {
    let source = "trigger T on Account(before insert){
 void first(){return;}
 void last(){}
 Integer x=1;
}";
    for (filter, hits) in [
        ("@RealLoc=true()", vec![(2, 2), (3, 2)]),
        ("@RealLoc=false()", vec![(1, 1)]),
        (
            "following-sibling::Method[1][@Image='invoke']",
            vec![(3, 2)],
        ),
        (
            "preceding-sibling::Method[@Image='first']",
            vec![(1, 1), (3, 2)],
        ),
        ("preceding-sibling::Method[1][@Image='first']", vec![(3, 2)]),
        ("count(.//ReturnStatement)=1", vec![(2, 2)]),
    ] {
        assert_eq!(
            context_hits(&format!("//UserTrigger/Method[{filter}]"), source),
            hits,
            "{filter}"
        );
    }
    assert!(
        context_hits(
            "//VariableDeclarationStatements[following-sibling::ReturnStatement]",
            source
        )
        .is_empty()
    );
}

#[test]
fn statement_siblings_and_qualified_arguments() {
    let source = "class C { Integer f(){
 Integer x=1;
 if(x==0){return 0;}
 debug(x);
 System.debug(x);
 return x;
}}";
    assert_eq!(
        context_hits(
            "//VariableDeclarationStatements[following-sibling::ReturnStatement]",
            source
        ),
        [(2, 2)]
    );
    assert_eq!(
        context_hits(
            "//ReturnStatement[ancestor::Method[@Image='f']][preceding-sibling::VariableDeclarationStatements]",
            source
        ),
        [(6, 2)]
    );
    assert_eq!(
        context_hits(
            "//MethodCallExpression[count(./ReferenceExpression/following-sibling::*)=1]",
            source
        ),
        [(5, 2)]
    );
}

#[test]
fn xpath_properties_are_typed_and_rule_local() {
    let src = "class C {void f(){foo(1);bar();}}";
    let spec = |expr: &str, props: &str| {
        format!(
            "select=['Policy']\n[[xpath]]\nname='Policy'\nmessage='Warn'\nexpression={expr:?}\nproperties={{ {props} }}"
        )
    };
    for (expr, props, count) in [
        (
            "$enabled and @MethodName=$names and @InputParametersSize>=$min",
            "enabled=true, names=['foo','bar'], min=1",
            1,
        ),
        ("$enabled", "enabled=false", 0),
        ("@MethodName=$name", "name='foo'", 1),
        ("@MethodName=$names", "names=[]", 0),
        ("@MethodName!=$name", "name='bar'", 1),
        ("starts-with(@MethodName,$prefix)", "prefix='f'", 1),
        ("@MethodName=$name", r#"name="foo' or @MethodName='bar""#, 0),
        ("@MethodName='$name'", "name='foo'", 0),
    ] {
        let toml = spec(&format!("//MethodCallExpression[{expr}]"), props);
        assert_eq!(
            Workspace::new(config(&toml))
                .unwrap()
                .linter()
                .lint("C.cls", src)
                .len(),
            count,
            "{expr}"
        );
    }
    for (expr, props) in [
        ("$flag", "flag='true'"),
        ("$flag", "Flag=true"),
        ("@MethodName=$name", "name=false"),
        ("contains(@MethodName,$value)", "value=['foo']"),
        ("@InputParametersSize=$min", "min=-1"),
        ("@InputParametersSize=$min", "min='1'"),
        ("$flag", "flag=true,xpath=false"),
        ("$flag", "flag=true,'bad key'=1"),
    ] {
        let toml = spec(&format!("//MethodCallExpression[{expr}]"), props);
        assert!(Config::parse(&toml, Path::new(".")).is_err(), "{props}");
    }
}

#[test]
fn regex_selectors_use_original_names_and_xpath_search_semantics() {
    let src = "@isTest class Outer {
 @AuraEnabled void run(){System.debug(1);}
 class Nested {}
}";
    for (expr, hits) in [
        ("//Annotation[matches(@RawName,'^[a-z]')]", vec![(1, 1)]),
        (
            "//ModifierNode/Annotation[matches(@Image,'^IsTest$')]",
            vec![(1, 1)],
        ),
        (
            "//Annotation[matches(lower-case(@RawName),'aura')]",
            vec![(2, 2)],
        ),
        (
            "//UserClass[descendant::ModifierNode/Annotation[matches(@Image,'Enabled$')]]",
            vec![(1, 9)],
        ),
        (
            "//UserClass[descendant::ModifierNode/Annotation[@Image='TestSetup']]",
            vec![],
        ),
        ("//UserClass[matches(@Image,'est')]", vec![(3, 2)]),
        ("//UserClass[matches(@Image,'^outer$')]", vec![]),
        ("//UserClass[matches(@Image,'^outer$','i')]", vec![(1, 9)]),
        (
            "//MethodCallExpression[matches(@FullMethodName,'^System\\.debug$')]",
            vec![(2, 26)],
        ),
    ] {
        assert_eq!(context_hits(expr, src), hits, "{expr}");
    }
    let trigger = "trigger Local on Account(before insert){}";
    for expr in [
        "//UserTrigger[@Image='Local']",
        "//UserTrigger[matches(lower-case(@SimpleName),'^local$')]",
        "//Method[@Image='invoke']",
    ] {
        assert_eq!(context_hits(expr, trigger), [(1, 1)]);
    }
    assert!(context_hits("//UserTrigger", src).is_empty());
    assert!(context_hits("//UserTrigger[@Image='invoke']", trigger).is_empty());
}

#[test]
fn regex_rejects_nonportable_syntax_and_invalid_pattern_bindings() {
    for pattern in [
        r"'\w+'",
        "'(?i)abc'",
        "'[a-z-[x]]'",
        "'['",
        "'abc','s'",
        "concat('a')",
        "concat('a', string-join($names,','))",
    ] {
        assert!(
            predicate_config(&format!("matches(@MethodName,{pattern})")).is_err(),
            "{pattern}"
        );
    }
    let policy = r#"select=['Naming']
[[xpath]]
name='Naming'
message='Check'
expression=" //UserTrigger[matches(@Image,concat('^', $prefix, '(',string-join($names,'|'),')$'),'i')]"
properties={prefix='my', names=['Job','Task']}
"#;
    let ws = Workspace::new(config(policy)).unwrap();
    for (name, count) in [
        ("MyJob", 1),
        ("MyTask", 1),
        ("OtherTask", 0),
        ("MyTaskX", 0),
    ] {
        assert_eq!(
            ws.linter()
                .lint(
                    "T.trigger",
                    &format!("trigger {name} on Account(before insert){{}}")
                )
                .len(),
            count
        );
    }
    for invalid in [
        policy.replace("'|'", "','"),
        policy.replace("['Job','Task']", "'Job'"),
    ] {
        assert!(Config::parse(&invalid, Path::new(".")).is_err());
    }
}

#[test]
fn pmd_messages_are_opt_in_and_checked_before_linting() {
    let rule = |expression: &str, message: &str| {
        format!(
            "select=['Label']\n[[xpath]]\nname='Label'\nexpression={expression:?}\nmessage={message:?}\n"
        )
    };
    let literal = rule("//UserClass", "Don't replace {0} or ${x}");
    let ws = Workspace::new(config(&literal)).unwrap();
    assert_eq!(
        ws.linter().lint("A.cls", "class A {}")[0].message,
        "Don't replace {0} or ${x}"
    );
    for (expr, expected) in [
        ("//UserTrigger", "Local"),
        ("//Method", "invoke"),
        ("//VariableDeclarationStatements", "null"),
        ("//MethodCallExpression", "debug"),
    ] {
        let toml = rule(expr, "{0}") + "pmd_message=true";
        let ws = Workspace::new(config(&toml)).unwrap();
        let hits = ws.linter().lint(
            "Local.trigger",
            "trigger Local on Account(before insert){ Integer i=1; System.debug(i); }",
        );
        assert_eq!(hits[0].message, expected);
    }
    for message in [
        "{1}",
        "{0,number}",
        "}",
        "${missing}",
        "${name",
        "${blank}",
        "${bad}",
    ] {
        let toml =
            rule("//Method", message) + "pmd_message=true\nproperties={ blank='', bad=\"a\\nb\" }";
        assert!(Config::parse(&toml, Path::new(".")).is_err(), "{message}");
    }
}

#[test]
fn soql_keeps_query_text_and_excludes_sosl_and_subqueries() {
    let source = "class C { void run() {
[  select Id, (select Id from Contacts) from Account WHERE Id=:ids[0] ];
[SELECT Id FROM Account with
 USER_MODE];
[FIND 'abc' IN ALL FIELDS RETURNING Account(Id)];
}}";
    for (query, expected) in [
        ("//SoqlExpression", vec![(2, 1), (3, 1)]),
        (
            "//SoqlExpression[ancestor::Method[@Image='run']][ancestor::UserClass[@Image='C']][starts-with(@Query,'select')][ends-with(@Query,':ids[0]')]",
            vec![(2, 1)],
        ),
        (
            r"//SoqlExpression[matches(@Query,'WITH\s+USER_MODE','i')]",
            vec![(3, 1)],
        ),
        (
            "//SoqlExpression[contains(lower-case(@Query),'user_mode')]",
            vec![(3, 1)],
        ),
    ] {
        assert_eq!(context_hits(query, source), expected, "{query}");
    }
}

#[test]
fn string_literals_preserve_escapes_and_apex_bind_context() {
    let src = r"@SuppressWarnings('Other') class C {
 void f(){
 Account a=[SELECT Id FROM Account WHERE Name='text' AND Id=:lookup('bind')];
 log(('wrapped'));
 log('one' + 'two');
 log(1, true, null);
 log('a\nb');
 log('');
 }
}";
    let strings = "//LiteralExpression[@String=true()]";
    let lines = |query: &str| {
        context_hits(query, src)
            .into_iter()
            .map(|(l, _)| l)
            .collect::<Vec<_>>()
    };
    assert_eq!(lines(strings), [3, 4, 5, 5, 7, 8]);
    assert_eq!(
        lines(&format!(
            r"{strings}[ancestor::Method[@Image='f']][@Image='a\nb']"
        )),
        [7]
    );
    assert_eq!(
        lines("//MethodCallExpression[LiteralExpression[@String=true()]]"),
        [3, 4, 7, 8]
    );
    assert_eq!(
        lines("//MethodCallExpression[LiteralExpression[@String=true()][@Image='wrapped']]"),
        [4]
    );
    assert_eq!(
        lines("//MethodCallExpression[LiteralExpression[@String=true()][@Image='']]"),
        [8]
    );
    for expr in [
        "//LiteralExpression",
        "//LiteralExpression[@String=false()]",
        "//MethodCallExpression[LiteralExpression]",
        "//SoqlExpression[@Image='x']",
        "//SoqlExpression[@CanonicalQuery='x']",
    ] {
        let toml = format!("[[xpath]]\nname='Policy'\nmessage='Check'\nexpression={expr:?}");
        assert!(Config::parse(&toml, Path::new(".")).is_err(), "{expr}");
    }
}
