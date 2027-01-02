//! End-to-end tests of the library entry points, suppressions and rule selection.

use aplint::{Linter, lint_source, rules};

fn lint_all(src: &str) -> Vec<(&'static str, usize)> {
    Linter::new(rules::all())
        .lint("Test.cls", src)
        .into_iter()
        .map(|d| (builtin_code(d.code), d.line))
        .collect()
}

#[test]
fn clean_fixture_has_no_findings() {
    let src = std::fs::read_to_string("tests/fixtures/Clean.cls").unwrap();
    assert_eq!(lint_all(&src), vec![]);
}

#[test]
fn codes_are_unique_and_match_category() {
    let all = rules::all();
    let mut codes: Vec<_> = all.iter().map(|r| r.meta().code).collect();
    codes.dedup();
    assert_eq!(codes.len(), all.len(), "duplicate rule codes");
    for r in &all {
        let m = r.meta();
        let digit = match m.category {
            rules::Category::AppExchange => '0',
            rules::Category::Graph => {
                assert!(m.code.starts_with("GE"));
                '0'
            }
            rules::Category::Metadata => {
                assert!(m.code.starts_with("MD"));
                '0'
            }
            rules::Category::BestPractices => '1',
            rules::Category::CodeStyle => '2',
            rules::Category::Design => '3',
            rules::Category::ErrorProne => '4',
            rules::Category::Performance => '5',
            rules::Category::Security => '6',
            rules::Category::Flow => '7',
            rules::Category::Regex => '9',
            rules::Category::Aura | rules::Category::Locker => {
                assert!(m.code.starts_with("AU"));
                '0'
            }
            rules::Category::Lwc => {
                assert!(
                    ["LP", "LW", "LT"]
                        .iter()
                        .any(|prefix| m.code.starts_with(prefix))
                );
                '0'
            }
            rules::Category::Documentation => '8',
        };
        assert_eq!(
            m.code.chars().nth(2),
            Some(digit),
            "{} is in the wrong range",
            m.code
        );
        if matches!(
            m.category,
            rules::Category::AppExchange | rules::Category::Graph
        ) {
            assert!(m.is_apex() && !m.kinds.is_empty());
            assert_eq!(m.pmd_ref(), None);
        } else if !m.is_apex() {
            assert!(
                m.kinds.is_empty(),
                "text or flow rule {} lists node kinds",
                m.code
            );
            assert_eq!(m.pmd_ref(), None);
        } else {
            assert!(!m.kinds.is_empty(), "{} listens to no node kinds", m.code);
            assert_eq!(
                m.pmd_ref(),
                Some(format!("category/apex/{}.xml/{}", m.category, m.name))
            );
        }
    }
}

#[test]
fn selectors() {
    let all = rules::all();
    let pick = |s: &str| -> Vec<&str> {
        all.iter()
            .filter(|r| rules::matches(r.meta(), s))
            .map(|r| r.meta().code)
            .collect()
    };
    assert_eq!(pick("AL0").len(), 13);
    assert_eq!(pick("AL0"), pick("appexchange"));
    assert_eq!(pick("AL401"), vec!["AL401"]);
    assert_eq!(pick("emptycatchblock"), vec!["AL401"]);
    assert!(pick("AL4").iter().all(|c| c.starts_with("AL4")));
    assert!(pick("AL4").len() > 1);
    assert!(pick("security").iter().all(|c| c.starts_with("AL6")));
    assert_eq!(pick("all").len(), all.len());
    assert!(pick("nope").is_empty());
    assert!(pick("flow").iter().all(|c| c.starts_with("AL7")));
    // Lightning Flow Scanner's names and ids select the same rules.
    assert_eq!(pick("MissingFaultPath"), vec!["AL706"]);
    assert_eq!(pick("missing-fault-path"), vec!["AL706"]);
    assert_eq!(pick("hardcodedid"), vec!["AL704"]);
}

const FLOW: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<Flow xmlns="http://soap.sforce.com/2006/04/metadata">
    <loops>
        <name>L</name>
    </loops>
    <label>F</label>
    <startElementReference>L</startElementReference>
</Flow>
"#;

#[test]
fn flows_get_flow_rules_only() {
    let got: Vec<(&str, usize)> = Linter::new(rules::all())
        .lint("force-app/flows/F.flow-meta.xml", FLOW)
        .into_iter()
        .map(|d| (builtin_code(d.code), d.line))
        .collect();
    assert_eq!(got, vec![("AL705", 2), ("AL705", 3), ("AL707", 3)]);
    // Apex rules see no flows, flow rules no Apex, and broken XML is skipped.
    assert_eq!(lint_all(FLOW), vec![]);
    assert!(
        Linter::new(rules::all())
            .lint("F.flow", "<Flow>")
            .is_empty()
    );
    // Flow Scanner skips a flow without a start element or a label, and so
    // does aplint.
    let no_label = FLOW.replace("    <label>F</label>\n", "");
    assert!(
        Linter::new(rules::all())
            .lint("F.flow", &no_label)
            .is_empty()
    );
    let no_start = FLOW.replace("    <startElementReference>L</startElementReference>\n", "");
    assert!(
        Linter::new(rules::all())
            .lint("F.flow", &no_start)
            .is_empty()
    );
}

const EMPTY_CATCH: &str = "try { x(); } catch (Exception e) { }";

#[test]
fn suppress_next_line_comment() {
    let src = format!(
        "public with sharing class Foo {{ void m() {{\n// aplint-disable-next-line AL401\n{EMPTY_CATCH}\n// aplint-disable-next-line EmptyCatchBlock\n{EMPTY_CATCH}\n// aplint-disable-next-line AL999\n{EMPTY_CATCH}\n// aplint-disable-next-line\n{EMPTY_CATCH}\n}} }}"
    );
    let rule = rules::all()
        .into_iter()
        .filter(|r| r.meta().code == "AL401")
        .collect::<Vec<_>>();
    let got: Vec<usize> = lint_source("Foo.cls", &src, &rule)
        .into_iter()
        .map(|d| d.line)
        .collect();
    assert_eq!(got, vec![7]);
}

#[test]
fn suppress_next_line_on_line_two() {
    let src = format!(
        "// aplint-disable-next-line
{EMPTY_CATCH}"
    );
    let src = format!("public class Foo {{ void m() {{ {src} }} }}");
    assert!(!lint_all(&src).iter().any(|(c, _)| *c == "AL401"));
}

#[test]
fn complexity_messages_name_the_member() {
    let ifs = "if (a) { } ".repeat(9);
    let src =
        format!("public class C {{ C(Boolean a) {{ {ifs} }} void m(Boolean a) {{ {ifs} }} }}");
    let msgs: Vec<String> = Linter::new(rules::all())
        .lint("C.cls", &src)
        .into_iter()
        .filter(|d| d.code == "AL303")
        .map(|d| d.message)
        .collect();
    assert!(
        msgs.contains(&"The constructor 'C' has a cyclomatic complexity of 10".to_string()),
        "{msgs:?}"
    );
    assert!(
        msgs.contains(&"The method 'm' has a cyclomatic complexity of 10".to_string()),
        "{msgs:?}"
    );
}

#[test]
fn query_messages_name_the_language() {
    let src = "public class C { void m(List<Account> xs) { for (Account x : xs) {
        List<Account> a = [SELECT Id FROM Account];
        List<List<SObject>> b = [FIND 'x' IN ALL FIELDS RETURNING Account];
    } } }";
    let msgs: Vec<(&str, usize, String)> = Linter::new(rules::all())
        .lint("C.cls", src)
        .into_iter()
        .filter(|d| d.code == "AL501" || d.code == "AL504")
        .map(|d| (builtin_code(d.code), d.line, d.message))
        .collect();
    let want = [
        (
            "AL501",
            2,
            "SOQL query inside a loop; move it outside the loop and bulkify",
        ),
        (
            "AL501",
            3,
            "SOSL query inside a loop; move it outside the loop and bulkify",
        ),
        (
            "AL504",
            2,
            "Avoid SOQL queries without a WHERE or LIMIT clause",
        ),
        (
            "AL504",
            3,
            "Avoid SOSL queries without a WHERE or LIMIT clause",
        ),
    ];
    for (code, line, msg) in want {
        assert!(
            msgs.contains(&(code, line, msg.to_string())),
            "{code} {line} {msg}: {msgs:?}"
        );
    }
}

#[test]
fn severity_names() {
    use aplint::diagnostic::Severity;
    assert_eq!(Severity::Error.as_str(), "error");
    assert_eq!(Severity::Warning.as_str(), "warning");
    assert_eq!(Severity::Info.as_str(), "info");
}

#[test]
fn suppress_nopmd() {
    let src =
        format!("public class Foo {{ void m() {{\n{EMPTY_CATCH} // NOPMD\n{EMPTY_CATCH}\n}} }}");
    let got: Vec<_> = lint_all(&src)
        .into_iter()
        .filter(|(c, _)| *c == "AL401")
        .collect();
    assert_eq!(got, vec![("AL401", 3)]);
}

#[test]
fn suppress_warnings_annotation() {
    let src = format!(
        "public class Foo {{
  @SuppressWarnings('PMD.EmptyCatchBlock')
  void a() {{ {EMPTY_CATCH} }}
  @SuppressWarnings('PMD.AvoidDebugStatements, PMD.EmptyCatchBlock')
  void b() {{ {EMPTY_CATCH} }}
  @SuppressWarnings('PMD')
  void c() {{ {EMPTY_CATCH} }}
  @SuppressWarnings('aplint:AL401')
  void d() {{ {EMPTY_CATCH} }}
  @SuppressWarnings('PMD.AvoidDebugStatements')
  void e() {{ {EMPTY_CATCH} }}
  @SuppressWarnings('other:AL401')
  void f() {{ {EMPTY_CATCH} }}
  @SuppressWarnings('aplint:AL999')
  void g() {{ {EMPTY_CATCH} }}
}}"
    );
    let got: Vec<_> = lint_all(&src)
        .into_iter()
        .filter(|(c, _)| *c == "AL401")
        .collect();
    assert_eq!(got, vec![("AL401", 11), ("AL401", 13), ("AL401", 15)]);
}

#[test]
fn class_level_suppression_covers_members() {
    let src = format!(
        "@SuppressWarnings('PMD')\npublic class Foo {{ void m() {{ {EMPTY_CATCH} System.debug('x'); }} }}"
    );
    assert_eq!(lint_all(&src), vec![]);
}

#[test]
fn syntax_errors_do_not_panic() {
    let _ = lint_all("public class { void ( { try catch");
    let _ = lint_all("");
}

#[test]
fn rules_exist_in_pmd() {
    let known = std::fs::read_to_string("tests/pmd_rules.txt").unwrap();
    let known: std::collections::HashSet<(&str, &str)> = known
        .lines()
        .filter(|l| !l.starts_with('#') && !l.trim().is_empty())
        .filter_map(|l| l.split_once(' '))
        .collect();
    // Flow rules are named after Code Analyzer's Flow Scanner, not PMD.
    for r in rules::all()
        .into_iter()
        .filter(|r| r.meta().pmd_ref().is_some())
    {
        let m = r.meta();
        assert!(
            known.contains(&(m.category.as_str(), m.name)),
            "{} {}: no PMD rule '{}' in category '{}' (see tests/pmd_rules.txt)",
            m.code,
            m.name,
            m.name,
            m.category
        );
    }
}

#[test]
fn apex_index_and_one_file_agree() {
    for (code, src) in [
        ("AL310", include_str!("fixtures/rules/AL310_scope.cls")),
        ("AL310", include_str!("fixtures/rules/AL310_resolution.cls")),
        ("AL310", include_str!("fixtures/rules/AL310_dispatch.cls")),
        ("AL310", include_str!("fixtures/rules/AL310_properties.cls")),
        ("AL310", include_str!("fixtures/rules/AL310_overloads.cls")),
        ("AL310", include_str!("fixtures/rules/AL310_tests.cls")),
        ("AL417", include_str!("fixtures/rules/AL417_inherited.cls")),
    ] {
        let mut linter = Linter::new(
            rules::all()
                .into_iter()
                .filter(|r| r.meta().code == code)
                .collect(),
        );
        let lines = |ds: Vec<aplint::diagnostic::Diagnostic>| {
            ds.into_iter()
                .map(|d| (d.line, d.message))
                .collect::<Vec<_>>()
        };
        let expected = lines(linter.lint("Example.cls", src));
        assert!(!expected.is_empty());
        let file = aplint::ApexFile::new(src.to_owned()).unwrap();
        linter.set_parsed_apex([&file]);
        assert_eq!(lines(linter.lint_parsed("Example.cls", &file)), expected);
        linter.set_apex([src]);
        assert_eq!(lines(linter.lint("Example.cls", src)), expected);
    }
}

#[test]
fn unused_method_resolves_cross_file_arguments_in_either_order() {
    let service = "class Service {
        static void load(Id key) {}
        static void load(String key) {}
        static void clear(Set<Id> keys) {}
        static void clear(Set<String> keys) {}
        static void ambiguous(Id key) {}
        static void ambiguous(String key) {}
    }";
    let factory = "class Factory {
        static Id key() { return null; }
        static String key(Integer x) { return null; }
        static Id choose(Integer x) { return null; }
        static String choose(String x) { return null; }
    }";
    let client = "class Client {
        void run(Map<Id, Map<String, Account>> records) {
            Service.load(Factory.key());
            Service.clear(records.keySet());
            Service.ambiguous(Factory.choose(unknown));
        }
    }";
    for sources in [[service, factory, client], [client, factory, service]] {
        let mut linter = Linter::new(
            rules::all()
                .into_iter()
                .filter(|r| r.meta().code == "AL310")
                .collect(),
        );
        linter.set_apex(sources);
        let lines: Vec<_> = linter
            .lint("Service.cls", service)
            .into_iter()
            .map(|d| d.line)
            .collect();
        assert_eq!(lines, [3, 5]);
    }
}

#[test]
fn unused_method_keeps_nested_test_helpers_separate() {
    let first = "@IsTest class FirstTest {
        class Builder {
            public Builder configure() { return this; }
            public void save() {}
        }
        static Builder create() { return new Builder(); }
        @IsTest static void testSave() { create().configure().save(); }
    }";
    let second = "@IsTest class SecondTest {
        class Builder {
            public Builder configure() { return this; }
            public void save() {}
        }
        @IsTest static void testSetupOnly() { new Builder().configure(); }
    }";
    let mut linter = Linter::new(
        rules::all()
            .into_iter()
            .filter(|r| r.meta().code == "AL310")
            .collect(),
    );
    linter.set_apex([first, second]);
    assert!(linter.lint("FirstTest.cls", first).is_empty());
    let findings = linter.lint("SecondTest.cls", second);
    assert_eq!(findings.len(), 1);
    assert_eq!(findings[0].line, 4);
}

#[test]
fn unused_method_distinguishes_standalone_and_indexed_public_apis() {
    let src = "public class Counter {
        private Integer count = 0;
        public Integer increment() { return ++count; }
    }";
    let mut linter = Linter::new(
        rules::all()
            .into_iter()
            .filter(|r| r.meta().code == "AL310")
            .collect(),
    );
    assert!(linter.lint("Counter.cls", src).is_empty());
    linter.set_apex([src]);
    let findings = linter.lint("Counter.cls", src);
    assert_eq!(findings.len(), 1);
    assert_eq!(findings[0].line, 3);
    linter.set_apex([
        src,
        "class Client { Integer next(Counter c) { return c.increment(); } }",
    ]);
    assert!(linter.lint("Counter.cls", src).is_empty());
}

#[test]
fn regex_targets_and_scopes() {
    let linter = Linter::new(
        rules::all()
            .into_iter()
            .filter(|r| rules::matches(r.meta(), "regex"))
            .collect(),
    );
    assert_eq!(linter.rules().len(), 6);
    assert!(!linter.has_apex_rules());
    let scan = |path, src| {
        linter
            .lint(path, src)
            .into_iter()
            .map(|d| (builtin_code(d.code), d.line, d.column))
            .collect::<Vec<_>>()
    };
    assert_eq!(
        scan(
            "X.TRIGGER",
            "?  \r\n\r\n\t \r\n// aplint-disable-next-line AL903\r\nblacklist\r\n"
        ),
        [("AL901", 1, 2), ("AL901", 3, 1), ("AL902", 3, 1)]
    );
    assert_eq!(
        scan("x.js", "? WHITE list2 slaves enslaved  \n"),
        [("AL903", 1, 3), ("AL903", 1, 15)]
    );
    assert_eq!(
        scan("x.flow-meta.xml", "<apiVersion>19.0</apiVersion>"),
        [("AL904", 1, 13)]
    );
    assert_eq!(
        scan(
            "x.cls",
            "do { Limits.getHeapSize(); Limits.getHeapSize(); }"
        ),
        [("AL905", 1, 6)]
    );
}

fn builtin_code(code: std::borrow::Cow<'static, str>) -> &'static str {
    let std::borrow::Cow::Borrowed(code) = code else {
        panic!("expected a built-in rule")
    };
    code
}
