//! `aplint.toml`: parsing, path patterns, rule options and the CLI.

use aplint::{Linter, Workspace, config::Config, rules};
use std::path::{Path, PathBuf};
use std::process::Command;

fn parse(src: &str) -> anyhow::Result<Config> {
    Config::parse(src, Path::new("/proj"))
}

fn codes(cfg: &Config, src: &str) -> Vec<&'static str> {
    Linter::with_options(rules::all(), cfg.options.clone())
        .lint("Test.cls", src)
        .into_iter()
        .map(|d| builtin_code(d.code))
        .collect()
}

#[test]
fn empty_config_is_the_default() {
    let cfg = parse("").unwrap();
    assert!(cfg.select.is_empty() && cfg.ignore.is_empty());
    assert!(!cfg.is_excluded(Path::new("/proj/force-app/A.cls")));
}

#[test]
fn rejects_mistakes() {
    for (src, needle) in [
        ("selct = []", "unknown field"),
        ("select = ['AL999']", "unknown rule selector"),
        (
            "[per-file-ignores]\n'*.cls' = ['Nope']",
            "unknown rule selector",
        ),
        ("[rules.AL401]\nseverity = 'fatal'", "severity must be"),
        ("[rules.AL401]\nseverity = 1", "severity must be"),
        (
            "[rules.AL401]\nseverity = 'info'\n[rules.EmptyCatchBlock]\nseverity = 'error'",
            "duplicate severity",
        ),
        (
            "[rules.AL401]\nseverity = 'warning'\nx = 1",
            "has no options",
        ),
        ("[rules.Nope]\nx = 1", "unknown rule"),
        ("[rules.EmptyCatchBlock]\nx = 1", "has no options"),
        ("[rules.AL303]\nmethodLevel = 1", "unknown field"),
        ("[rules.AL303]\nmethodReportLevel = 'x'", "invalid type"),
        ("exclude = ['[']", "invalid pattern"),
    ] {
        let err = format!("{:#}", parse(src).unwrap_err());
        assert!(err.contains(needle), "{src:?}: {err}");
    }
}

#[test]
fn severity_overrides() {
    use aplint::diagnostic::Severity;
    let cfg = parse(
        "
        [rules.emptycatchblock]
        severity = 'info'
        [rules.AL901]
        severity = 'warning'
        [rules.AL705]
        severity = 'error'
        [rules.AL303]
        severity = 'error'
        methodReportLevel = 1
    ",
    )
    .unwrap();
    let linter = Linter::with_options(rules::all(), cfg.options);
    let apex = linter.lint(
        "X.cls",
        "class X { void m() { try {} catch (Exception e) {} } }  \n",
    );
    let level = |code| apex.iter().find(|d| d.code == code).unwrap().severity;
    assert_eq!(level("AL401"), Severity::Info);
    assert_eq!(level("AL901"), Severity::Warning);
    assert_eq!(level("AL303"), Severity::Error);
    let flow = linter.lint(
        "X.flow-meta.xml",
        include_str!("fixtures/rules/AL705.flow-meta.xml"),
    );
    assert!(
        flow.iter()
            .any(|d| d.code == "AL705" && d.severity == Severity::Error)
    );
}

#[test]
fn exclude_patterns() {
    let cfg =
        parse("exclude = ['legacy', 'force-app/gen/**', '*_Mock.cls', './sub/dir/']").unwrap();
    let ex = |p: &str| cfg.is_excluded(Path::new(p));
    // A name matches anywhere, including a directory and everything under it.
    assert!(ex("/proj/legacy"));
    assert!(ex("/proj/force-app/legacy/A.cls"));
    assert!(ex("/proj/a/B_Mock.cls"));
    // A path matches from the config's directory.
    assert!(ex("/proj/force-app/gen/x/A.cls"));
    assert!(!ex("/proj/other/force-app/gen/A.cls"));
    assert!(ex("/proj/sub/dir/A.cls"));
    assert!(!ex("/proj/sub/A.cls"));
    assert!(!ex("/proj/force-app/A.cls"));
    // `*` doesn't cross directories.
    assert!(
        !parse("exclude = ['force-app/*.cls']")
            .unwrap()
            .is_excluded(Path::new("/proj/force-app/x/A.cls"))
    );
}

#[test]
fn per_file_ignores() {
    let cfg =
        parse("[per-file-ignores]\n'*_Test.cls' = ['AL108', 'design']\n'**/legacy/**' = ['ALL']")
            .unwrap();
    let test = cfg.ignored_codes(Path::new("/proj/a/Foo_Test.cls"));
    assert!(test.contains(&"AL108".into()) && test.contains(&"AL303".into()));
    assert!(!test.contains(&"AL401".into()));
    assert_eq!(
        cfg.ignored_codes(Path::new("/proj/x/legacy/A.cls")).len(),
        rules::all().len()
    );
    assert!(cfg.ignored_codes(Path::new("/proj/a/Foo.cls")).is_empty());
}

#[test]
fn rule_options() {
    let nested = "class A { void m(Boolean a) { if (a) { if (a) { } } } }";
    assert!(!codes(&parse("").unwrap(), nested).contains(&"AL301"));
    let cfg = parse("[rules.AvoidDeeplyNestedIfStmts]\nproblemDepth = 2").unwrap();
    assert!(codes(&cfg, nested).contains(&"AL301"));

    let params = "class A { void m(Integer a, Integer b) { } }";
    let cfg = parse("[rules.AL302]\nminimum = 2").unwrap();
    assert!(codes(&cfg, params).contains(&"AL302"));

    let complex = "class A { void m(Boolean a) { if (a) { } if (a) { } } }";
    let cfg = parse("[rules.CyclomaticComplexity]\nmethodReportLevel = 3\nclassReportLevel = 100")
        .unwrap();
    assert_eq!(
        codes(&cfg, complex)
            .iter()
            .filter(|c| **c == "AL303")
            .count(),
        1
    );
    let cfg = parse("[rules.CyclomaticComplexity]\nclassReportLevel = 3").unwrap();
    assert_eq!(
        codes(&cfg, complex)
            .iter()
            .filter(|c| **c == "AL303")
            .count(),
        1
    );

    let split = "class A { void m() { Integer a = 1,\n b = 2; Integer c = 3; for (Integer i = 0, j = 0; i < j; i++) { } } }";
    let count = |cfg: &Config| codes(cfg, split).iter().filter(|c| **c == "AL207").count();
    assert_eq!(count(&parse("").unwrap()), 1);
    assert_eq!(
        count(&parse("[rules.OneDeclarationPerLine]\nstrictMode = true").unwrap()),
        2
    );
    assert_eq!(
        count(&parse("[rules.OneDeclarationPerLine]\nreportInForLoopInitializer = false").unwrap()),
        0
    );

    let debug = "class A { void m() { System.debug(LoggingLevel.DEBUG, 'x'); } }";
    assert!(!codes(&parse("").unwrap(), debug).contains(&"AL107"));
    let cfg = parse("[rules.DebugsShouldUseLoggingLevel]\nstrictMode = true").unwrap();
    assert!(codes(&cfg, debug).contains(&"AL107"));
    let bare = "class A { void m() { System.debug(DEBUG, 'x'); } }";
    assert!(codes(&cfg, bare).contains(&"AL107"));
    let info = "class A { void m() { System.debug(LoggingLevel.INFO, 'x'); } }";
    assert!(!codes(&cfg, info).contains(&"AL107"));
}

/// PMD's naming-rule tests with custom patterns.
#[test]
fn naming_pattern_options() {
    let count = |toml: &str, src: &str, code: &str| {
        codes(&parse(toml).unwrap(), src)
            .iter()
            .filter(|c| **c == code)
            .count()
    };
    let fields = "public class Foo {
    final static Integer constantField;
    final Integer FINAL_FIELD;
    static Integer STATIC_FIELD;
    Integer INSTANCE_FIELD;
}";
    let any = "'[a-zA-Z0-9_]+'";
    assert_eq!(count("", fields, "AL208"), 4);
    for p in [
        "constantPattern",
        "finalPattern",
        "staticPattern",
        "instancePattern",
    ] {
        let toml = format!("[rules.FieldNamingConventions]\n{p} = {any}");
        assert_eq!(count(&toml, fields, "AL208"), 3, "{p}");
    }
    let enums = "public class Foo { enum FooEnum { default } }";
    assert_eq!(count("", enums, "AL208"), 1);
    let toml = "[rules.AL208]\nenumConstantPattern = '[a-zA-Z0-9]+'";
    assert_eq!(count(toml, enums, "AL208"), 0);

    let params = "public class Foo {
    public Foo(final Integer FINAL_METHOD_PARAMETER, Integer METHOD_PARAMETER) { }
}";
    for p in ["finalMethodParameterPattern", "methodParameterPattern"] {
        let toml = format!("[rules.FormalParameterNamingConventions]\n{p} = {any}");
        assert_eq!(count(&toml, params, "AL209"), 1, "{p}");
    }

    let locals = "public class Foo {
    public Foo() {
        Integer LOCAL_VARIABLE;
        final Integer FINAL_LOCAL_VARIABLE;
    }
}";
    for p in ["finalLocalPattern", "localPattern"] {
        let toml = format!("[rules.LocalVariableNamingConventions]\n{p} = {any}");
        assert_eq!(count(&toml, locals, "AL210"), 1, "{p}");
    }

    let props = "public class Foo {
    public static Integer STATIC_PROPERTY { get; set; }
    public Integer INSTANCE_PROPERTY { get; set; }
}";
    for p in ["staticPattern", "instancePattern"] {
        let toml = format!("[rules.PropertyNamingConventions]\n{p} = {any}");
        assert_eq!(count(&toml, props, "AL211"), 1, "{p}");
    }

    let err = format!(
        "{:#}",
        parse("[rules.AL208]\nfinalPattern = '['").unwrap_err()
    );
    assert!(err.contains("regex"), "{err}");
}

/// PMD's `EmptyStatementBlock` tests with its properties set.
#[test]
fn empty_statement_block_options() {
    let count = |toml: &str, src: &str| {
        codes(&parse(toml).unwrap(), src)
            .iter()
            .filter(|c| **c == "AL413")
            .count()
    };
    let singleton = "public class Singleton {\n    private Singleton() {\n    }\n}";
    let key = "reportEmptyPrivateNoArgConstructor";
    assert_eq!(count("", singleton), 1);
    let on = format!("[rules.EmptyStatementBlock]\n{key} = true");
    assert_eq!(count(&on, singleton), 1);
    let off = format!("[rules.EmptyStatementBlock]\n{key} = false");
    assert_eq!(count(&off, singleton), 0);
    let with_param = "public class S {\n    private S(Integer a) {\n    }\n}";
    assert_eq!(count(&off, with_param), 1);

    let base = "public abstract class AbstractBaseClass {\n    public virtual void overrideMe() {\n    }\n}";
    assert_eq!(count("", base), 1);
    assert_eq!(
        count("[rules.AL413]\nreportEmptyVirtualMethod = true", base),
        1
    );
    assert_eq!(
        count("[rules.AL413]\nreportEmptyVirtualMethod = false", base),
        0
    );
}

/// PMD's design-rule tests that set rule properties, and NCSS scores (every
/// class and method, levels 1) checked against PMD 7.30.0.
#[test]
fn design_rule_options_match_pmd() {
    let cases: &[(&str, &str, &str, usize)] = &[
        // Few public fields
        (
            "ExcessivePublicCount",
            "minimum = 50",
            r#"public class Foo {
    public Integer foo;
}"#,
            0,
        ),
        // Too many public fields
        (
            "ExcessivePublicCount",
            "minimum = 2",
            r#"public class Foo {
    public Integer foo;
    public Integer bif;
    public Integer baz;
    public Integer bof;
}"#,
            1,
        ),
        // Static final
        (
            "ExcessivePublicCount",
            "minimum = 1",
            r#"public class Foo {
    public static final Integer foo;
    public static final Integer foo1;
    public static final Integer foo2;
    public static final Integer foo3;
}"#,
            0,
        ),
        // Some public methods
        (
            "ExcessivePublicCount",
            "minimum = 50",
            r#"public class Foo {
    public Integer foo1() {return 1;}
    public Integer foo2() {return 1;}
    public Integer foo3() {return 1;}
}"#,
            0,
        ),
        // Reduced minimum
        (
            "ExcessivePublicCount",
            "minimum = 2",
            r#"public class Foo {
    public Integer foo1() {return 1;}
    public Integer foo2() {return 1;}
    public Integer foo3() {return 1;}
}"#,
            1,
        ),
        // Private fields
        (
            "ExcessivePublicCount",
            "minimum = 50",
            r#"public class Foo {
    private static final Integer foo;
    private static final Integer foo1;
    private static final Integer foo2;
    private static final Integer foo3;
}"#,
            0,
        ),
        // Private methods
        (
            "ExcessivePublicCount",
            "minimum = 50",
            r#"public class Foo {
    private Integer foo1() {return 1;}
    private Integer foo2() {return 1;}
    private Integer foo3() {return 1;}
}"#,
            0,
        ),
        // #4509 class with inner classes
        (
            "ExcessivePublicCount",
            "minimum = 1",
            r#"public class OuterClass {
    public int outerField1;
    public int outerField2;
    public class InnerClass {
        public String field1;
        public int field2;
        public void method1() { }
        public void method2() { }
    }
}"#,
            2,
        ),
        // [apex] ExcessivePublicCount ignores properties #4596
        (
            "ExcessivePublicCount",
            "minimum = 4",
            r#"public class Example {
    public void publicMethod1() { }             // count: 1
    public Integer publicField;                 // count: 2
    public String publicProperty1 {get; set; }  // count: 3
    public String publicProperty2 {             // count: 4
        get {
            return publicProperty2;
        }
        set {
            publicProperty2 = value;
        }
    }
    private String privateProperty1 {get; set;}
}"#,
            1,
        ),
        // 3 fields, reduced max to 2
        (
            "TooManyFields",
            "maxfields = 2",
            r#"public class Foo {
    Integer a1;
    Integer a2;
    Integer a3;
}"#,
            1,
        ),
        // Full example
        (
            "NcssCount",
            "classReportLevel = 40\nmethodReportLevel = 5",
            r#"public class Foo extends Bar {
    int y, z, t;
    String q;
    {
        bar();
        int x;
        switch on
        x {
        when 1 { foo(); break; }
        when 2 { }
        when 3 { bar();
            break; }
        when else { break; }
        }
    }
    public Foo() {
        this(2);
    }
    public Foo(int z) {
        Random r = new Random();
        for (int j = -12; i < z; i++) {
            for (int k = -20; k < 20; k += j) {
                if (r.nextInt() == 42) {
                    System
                            .out
                            .println('Bye');
                    break;
                } else if (k > 12) {
                    continue;
                }
            }
        }
        super.f(z);
    }
    public void foo() {
        int x = 0;
        x++;
        do {
            if (x == 0) {
                x++;
            } else if (x == 1) {
                x = 0;
            } else {
                System.out.println('Bonjour');
                throw new ScaryException('Surprise!');
            }
        } while (x != 2);
    }
    public static void main(String[] args) {
        String k, l, m;
        int x;
        bar();
        do {
            x++;
        } while (x < 2);
        while (x < 4) {
            x++;
        }
        for (int i = 1; x < 6; ) {
            x += i;
        }
        {
            x++;
        }
        int p =
                2 + 4 + 5;
        try {
            x++;
        } catch (ArrayIndexOutOfBoundsException e) {
            e.printStackTrace();
        } catch (ThemAll pokemon) {
            pokemon.train();
        } finally {
            // Do nothing
        }
        bar();
        x = (int) bar();
        /*
         * This is
         * a comment
         */
        x.foobar();
    }
}"#,
            4,
        ),
        // private class should have comment if specified
        (
            "ApexDoc",
            "reportPrivate = true",
            r#"private class Foo { }"#,
            1,
        ),
        // private interface should have comment if specified
        (
            "ApexDoc",
            "reportPrivate = true",
            r#"private interface Foo { }"#,
            1,
        ),
        // private method should have comment if specified
        (
            "ApexDoc",
            "reportPrivate = true",
            r#"/**
 * Foo
 */
public class Foo {
    private void bar() { }
}"#,
            1,
        ),
        // protected method should have comment if specified
        (
            "ApexDoc",
            "reportProtected = true",
            r#"/**
 * Foo
 */
public class Foo {
    protected void bar() { }
}"#,
            1,
        ),
        // private property should have a comment if specified
        (
            "ApexDoc",
            "reportPrivate = true",
            r#"/**
 * Foo
 */
public class Foo {
    private Object Bar { get; set; }
}"#,
            1,
        ),
        // protected property should have a comment if specified
        (
            "ApexDoc",
            "reportProtected = true",
            r#"/**
 * Foo
 */
public class Foo {
    protected Object Bar { get; set; }
}"#,
            1,
        ),
        // #3566 [apex] ApexDoc: Verify use of reportMissingDescription, negative test specified
        (
            "ApexDoc",
            "reportMissingDescription = true",
            r#"/**
 */
public class Foo {
    /**
     */
    public Foo() {
    }
}"#,
            2,
        ),
        // #3566 [apex] ApexDoc: Verify use of reportMissingDescription, positive test
        (
            "ApexDoc",
            "reportMissingDescription = false",
            r#"/**
 */
public class Foo {
    /**
     */
    public Foo() {
    }
}"#,
            0,
        ),
        // property should have comment
        (
            "ApexDoc",
            "reportProperty = true",
            r#"/**
 * Foo
 */
public class Foo {
    global Object Bar { get; set; }
}"#,
            1,
        ),
        // property with missing description
        (
            "ApexDoc",
            "reportProperty = false",
            r#"/**
 * Foo
 */
public class Foo {
    /**
     */
    global Object Bar { get; set; }
}"#,
            1,
        ),
        // property does not need comment
        (
            "ApexDoc",
            "reportProperty = false",
            r#"/**
 * Foo
 */
public class Foo {
    global Object Bar { get; set; }
}"#,
            0,
        ),
    ];
    for (rule, props, src, want) in cases {
        let cfg = parse(&format!("[rules.{rule}]\n{props}")).unwrap();
        let got = Linter::with_options(rules::all(), cfg.options.clone())
            .lint("Test.cls", src)
            .into_iter()
            .filter(|d| d.rule == *rule)
            .count();
        assert_eq!(got, *want, "{rule} {props}:\n{src}");
    }
    assert_golden(
        "tests/fixtures/ncss",
        "[rules.NcssCount]\nmethodReportLevel = 1\nclassReportLevel = 1",
        "AL309",
    );
}

/// A fresh project directory for a CLI test.
fn project(name: &str, config: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("aplint-config-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(dir.join("src/legacy")).unwrap();
    std::fs::create_dir_all(dir.join("src/deep")).unwrap();
    let bad = "public class X { void m() { try { } catch (Exception e) { } } }";
    std::fs::write(dir.join("src/A.cls"), bad).unwrap();
    std::fs::write(dir.join("src/A_Test.cls"), bad).unwrap();
    std::fs::write(dir.join("src/legacy/L.cls"), bad).unwrap();
    std::fs::write(dir.join("aplint.toml"), config).unwrap();
    dir
}

fn run(dir: &Path, cwd: &Path, args: &[&str]) -> (String, i32) {
    let out = Command::new(env!("CARGO_BIN_EXE_aplint"))
        .current_dir(cwd)
        .args(["check", "--format", "json"])
        .args(args)
        .arg(dir.join("src"))
        .output()
        .unwrap();
    let mut files: Vec<String> = serde_json::from_slice::<Vec<serde_json::Value>>(&out.stdout)
        .unwrap_or_default()
        .iter()
        .map(|d| {
            let p = d["path"].as_str().unwrap().replace('\\', "/");
            format!(
                "{} {}",
                p.rsplit('/').next().unwrap(),
                d["code"].as_str().unwrap()
            )
        })
        .collect();
    files.sort();
    files.dedup();
    (files.join(","), out.status.code().unwrap_or(-1))
}

#[test]
fn workspace_matches_cli_and_reloads_files() {
    let dir = project(
        "workspace",
        r#"
select = ["AL202"]
ignore = ["AL406"]
exclude = ["legacy"]
[per-file-ignores]
"*_Test.cls" = ["AL401"]
"#,
    );
    let src = dir.join("src");
    std::fs::write(src.join("notes.md"), "blacklist").unwrap();
    // Text rules discover binary assets, but invalid UTF-8 in them is not a source read error.
    std::fs::write(src.join("asset.dat"), [0xff]).unwrap();
    let config = Config::discover(&src).unwrap();
    let workspace = Workspace::with_selectors(
        config,
        &["AL401".into(), "AL406".into(), "regex".into()],
        &["AL902".into()],
    )
    .unwrap();
    assert_eq!(
        workspace
            .rules()
            .iter()
            .map(|r| r.meta().code)
            .collect::<Vec<_>>(),
        ["AL401", "AL901", "AL903", "AL904", "AL905", "AL906"]
    );
    let result = workspace.lint(&[&src]).unwrap();
    assert_eq!(result.files_checked, 4);
    assert!(result.warnings.is_empty());
    assert_eq!(
        result
            .diagnostics
            .iter()
            .map(|d| d.code.as_ref())
            .collect::<Vec<_>>(),
        ["AL401", "AL903"]
    );
    let cli = Command::new(env!("CARGO_BIN_EXE_aplint"))
        .current_dir(&dir)
        .args([
            "check",
            "--select",
            "AL401,AL406,regex",
            "--ignore",
            "AL902",
            "--format",
            "json",
        ])
        .arg(&src)
        .output()
        .unwrap();
    assert_eq!(cli.status.code(), Some(1));
    assert_eq!(
        serde_json::from_slice::<serde_json::Value>(&cli.stdout).unwrap(),
        serde_json::to_value(&result).unwrap()["diagnostics"]
    );
    std::fs::write(src.join("A.cls"), [0xff]).unwrap();
    std::fs::write(src.join("notes.md"), "allowlist").unwrap();
    let updated = workspace.lint(&[src]).unwrap();
    assert!(updated.diagnostics.is_empty());
    assert_eq!(updated.warnings.len(), 1);
    assert!(updated.warnings[0].contains("A.cls"));
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn workspace_rejects_invalid_inputs() {
    let config = Config::new(Path::new("."));
    assert!(config.selected_rules(&["NoSuchRule".into()], &[]).is_err());
    assert!(config.selected_rules(&[], &["NoSuchRule".into()]).is_err());
    assert!(
        Workspace::new(config)
            .unwrap()
            .with_manifests(&["missing/package.xml"])
            .is_err()
    );
}

#[test]
fn cli_severity_preserves_exit_status() {
    let dir = project(
        "severity",
        "select = ['AL401']\n[rules.AL401]\nseverity = 'info'",
    );
    for (format, field, expected) in [
        ("json", "/0/severity", "info"),
        ("sarif", "/runs/0/results/0/level", "note"),
    ] {
        let out = Command::new(env!("CARGO_BIN_EXE_aplint"))
            .current_dir(&dir)
            .args(["check", "--format", format, "src/A.cls"])
            .output()
            .unwrap();
        assert_eq!(out.status.code(), Some(1));
        let report: serde_json::Value = serde_json::from_slice(&out.stdout).unwrap();
        assert_eq!(report.pointer(field).unwrap(), expected);
    }
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn cli_uses_nearest_config() {
    let dir = project(
        "nearest",
        "select = ['AL401', 'AL202']\nexclude = ['legacy']\n[per-file-ignores]\n'*_Test.cls' = ['EmptyCatchBlock']",
    );
    // Found from a subdirectory of the project.
    let (found, code) = run(&dir, &dir.join("src/deep"), &[]);
    assert_eq!(found, "A.cls AL401");
    assert_eq!(code, 1);
    // --select replaces the config's selection; --ignore adds to it.
    assert_eq!(run(&dir, &dir, &["--select", "AL2"]).0, "");
    assert_eq!(run(&dir, &dir, &["--ignore", "AL401"]).0, "");
    // --isolated ignores the config.
    let (all, _) = run(&dir, &dir, &["--isolated", "--select", "AL401"]);
    assert_eq!(all, "A.cls AL401,A_Test.cls AL401,L.cls AL401");
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn cli_explicit_config_and_errors() {
    let dir = project("explicit", "select = ['AL401']");
    std::fs::write(
        dir.join("other.toml"),
        "select = ['AL406']
exclude = ['legacy']",
    )
    .unwrap();
    let other = dir.join("other.toml");
    assert_eq!(
        run(&dir, &dir, &["--config", other.to_str().unwrap()]).0,
        "A.cls AL406,A_Test.cls AL406"
    );

    std::fs::write(dir.join("aplint.toml"), "select = ['AL99']").unwrap();
    let out = Command::new(env!("CARGO_BIN_EXE_aplint"))
        .current_dir(&dir)
        .args(["check", "src"])
        .output()
        .unwrap();
    assert_eq!(out.status.code(), Some(1));
    let err = String::from_utf8_lossy(&out.stderr);
    assert!(
        err.contains("aplint.toml") && err.contains("unknown rule selector 'AL99'"),
        "{err}"
    );
    std::fs::remove_dir_all(&dir).unwrap();
}

/// Checks each source in `dir` against its `<file>.expected`: the findings of
/// rule `code` under `toml`, as `line: message`, which are PMD 7.30.0's output
/// with the thresholds at 1 (taken from PMD, not from aplint).
fn assert_golden(dir: &str, toml: &str, code: &str) {
    let cfg = parse(toml).unwrap();
    let mut files: Vec<PathBuf> = std::fs::read_dir(dir)
        .unwrap()
        .map(|e| e.unwrap().path())
        .filter(|p| p.extension().is_some_and(|e| e != "expected"))
        .collect();
    files.sort();
    assert!(!files.is_empty(), "{dir} has no sources");
    for path in files {
        let file = path.file_name().unwrap().to_str().unwrap();
        let src = std::fs::read_to_string(&path).unwrap();
        let want =
            std::fs::read_to_string(path.with_file_name(format!("{file}.expected"))).unwrap();
        let mut got: Vec<(usize, String)> = Linter::with_options(rules::all(), cfg.options.clone())
            .lint(file, &src)
            .into_iter()
            .filter(|d| d.code == code)
            .map(|d| (d.line, d.message))
            .collect();
        got.sort();
        let got: Vec<String> = got.into_iter().map(|(l, m)| format!("{l}: {m}")).collect();
        let want: Vec<&str> = want.lines().collect();
        assert_eq!(got, want, "{file}");
    }
}

/// PMD's scores, quirks included (the class's "highest" of no methods aside).
#[test]
fn cognitive_complexity_scores_match_pmd() {
    assert_golden(
        "tests/fixtures/cognitive",
        "[rules.CognitiveComplexity]
methodReportLevel = 1
classReportLevel = 1",
        "AL304",
    );

    // Defaults: methods at 15, classes at 50.
    let ifs = "if (a) { } ".repeat(15);
    let src = format!("class A {{ void m() {{ {ifs} }} }}");
    let cfg = parse("").unwrap();
    assert_eq!(
        codes(&cfg, &src).iter().filter(|c| **c == "AL304").count(),
        1
    );
}

#[test]
fn std_cyclomatic_complexity_scores_match_pmd() {
    assert_golden(
        "tests/fixtures/std_cyclomatic",
        "[rules.StdCyclomaticComplexity]
reportLevel = 1",
        "AL305",
    );

    // Defaults: level 10, both reports on.
    let ifs = "if (a) { } ".repeat(9);
    let src = format!("class A {{ void m() {{ {ifs} }} void n() {{ }} }}");
    let count = |toml: &str| {
        let cfg = parse(toml).unwrap();
        codes(&cfg, &src).iter().filter(|c| **c == "AL305").count()
    };
    // The method (10) and the class (highest 10).
    assert_eq!(count(""), 2);
    assert_eq!(
        count(
            "[rules.StdCyclomaticComplexity]
showClassesComplexity = false"
        ),
        1
    );
    assert_eq!(
        count(
            "[rules.StdCyclomaticComplexity]
showMethodsComplexity = false"
        ),
        1
    );
    assert_eq!(
        count(
            "[rules.StdCyclomaticComplexity]
reportLevel = 11"
        ),
        0
    );
}

#[test]
fn cli_manifest_scopes_the_run() {
    let dir = project("manifest", "select = ['AL401']");
    let manifest = |name: &str, types: &[(&str, &str)]| {
        let body: String = types
            .iter()
            .map(|(m, t)| format!("<types><members>{m}</members><name>{t}</name></types>"))
            .collect();
        let path = dir.join(name);
        std::fs::write(
            &path,
            format!("<?xml version=\"1.0\"?><Package xmlns=\"http://soap.sforce.com/2006/04/metadata\">{body}<version>62.0</version></Package>"),
        )
        .unwrap();
        path.to_str().unwrap().to_string()
    };
    let run_err = |args: &[&str]| {
        let out = Command::new(env!("CARGO_BIN_EXE_aplint"))
            .current_dir(&dir)
            .args(["check", "--format", "json"])
            .args(args)
            .arg(dir.join("src"))
            .output()
            .unwrap();
        (
            String::from_utf8_lossy(&out.stderr).into_owned(),
            out.status.code().unwrap_or(-1),
        )
    };

    let one = manifest("one.xml", &[("a", "ApexClass"), ("Ghost", "ApexClass")]);
    let (found, code) = run(&dir, &dir, &["--manifest", &one]);
    assert_eq!(found, "A.cls AL401");
    assert_eq!(code, 1);
    let (err, _) = run_err(&["--manifest", &one]);
    assert!(err.contains("ApexClass Ghost is in the manifest"), "{err}");
    assert!(!err.contains("ApexClass a "), "{err}");

    // Manifests combine; `*` matches every class.
    let two = manifest("two.xml", &[("L", "ApexClass")]);
    assert_eq!(
        run(&dir, &dir, &["--manifest", &one, "--manifest", &two]).0,
        "A.cls AL401,L.cls AL401"
    );
    let all = manifest("all.xml", &[("*", "ApexClass")]);
    assert_eq!(
        run(&dir, &dir, &["--manifest", &all]).0,
        "A.cls AL401,A_Test.cls AL401,L.cls AL401"
    );

    // No Apex in the manifest: nothing to lint, and that's not a failure.
    let none = manifest("none.xml", &[("Home", "ApexPage"), ("A", "ApexTrigger")]);
    assert_eq!(run(&dir, &dir, &["--manifest", &none]), (String::new(), 0));
    let (err, _) = run_err(&["--manifest", &none]);
    assert!(err.contains("ApexTrigger A is in the manifest"), "{err}");
    let pages = manifest("pages.xml", &[("Home", "ApexPage")]);
    let (err, code) = run_err(&["--manifest", &pages]);
    assert!(
        err.contains("lists no Apex classes, triggers or flows"),
        "{err}"
    );
    assert_eq!(code, 0);

    // A missing or malformed manifest is an error.
    std::fs::write(dir.join("bad.xml"), "<CustomObject/>").unwrap();
    let bad = dir.join("bad.xml");
    let (err, code) = run_err(&["--manifest", bad.to_str().unwrap()]);
    assert!(err.contains("invalid manifest"), "{err}");
    assert_eq!(code, 1);
    let (err, _) = run_err(&["--manifest", "nope.xml"]);
    assert!(err.contains("cannot read manifest"), "{err}");
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn cli_cyclic_subflow_follows_other_files() {
    let dir = project("cyclic", "select = ['CyclicSubflow']");
    std::fs::create_dir_all(dir.join("src/flows")).unwrap();
    for name in ["AL701", "AL701_callee"] {
        let file = format!("{name}.flow-meta.xml");
        std::fs::copy(
            Path::new("tests/fixtures/rules").join(&file),
            dir.join("src/flows").join(&file),
        )
        .unwrap();
    }
    let (found, code) = run(&dir, &dir, &[]);
    assert_eq!(
        found,
        "AL701.flow-meta.xml AL701,AL701_callee.flow-meta.xml AL701"
    );
    assert_eq!(code, 1);

    // A manifest scopes the findings, not the subflows that are followed.
    let manifest = dir.join("flows.xml");
    std::fs::write(
        &manifest,
        "<?xml version=\"1.0\"?><Package xmlns=\"http://soap.sforce.com/2006/04/metadata\"><types><members>AL701</members><name>Flow</name></types><version>62.0</version></Package>",
    )
    .unwrap();
    let (found, _) = run(&dir, &dir, &["--manifest", manifest.to_str().unwrap()]);
    assert_eq!(found, "AL701.flow-meta.xml AL701");
    let missing = dir.join("missing.xml");
    std::fs::write(
        &missing,
        "<Package><types><members>Ghost</members><name>Flow</name></types></Package>",
    )
    .unwrap();
    let result = Workspace::new(Config::discover(&dir).unwrap())
        .unwrap()
        .with_manifests(&[manifest, missing])
        .unwrap()
        .lint(&[dir.join("src")])
        .unwrap();
    assert_eq!(result.files_checked, 1);
    assert_eq!(result.diagnostics.len(), 1);
    assert_eq!(result.diagnostics[0].code, "AL701");
    assert_eq!(result.warnings.len(), 1);
    assert!(result.warnings[0].contains("Flow Ghost"));
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn apex_index_includes_sibling_packages_without_reporting_them() {
    let dir = project("apex-index", "");
    std::fs::write(
        dir.join("sfdx-project.json"),
        r#"{"packageDirectories":[{"path":"src"},{"path":"other"}]}"#,
    )
    .unwrap();
    std::fs::create_dir(dir.join("other")).unwrap();
    for (name, src) in [
        ("Key", "public interface Key {}"),
        (
            "Base",
            "public abstract class Base implements Key { public Boolean equals(Object x) { return true; } }",
        ),
        (
            "Caller",
            "class Caller { Map<Key,String> hidden; void go(){ Service.RUN(); } }",
        ),
    ] {
        std::fs::write(dir.join(format!("other/{name}.cls")), src).unwrap();
    }
    std::fs::write(dir.join("src/Service.cls"),"public class Service { Map<KEY,String> keys; public static void run(){} public static void dead(){} }").unwrap();
    let out = Command::new(env!("CARGO_BIN_EXE_aplint"))
        .current_dir(&dir)
        .args([
            "check",
            "src/Service.cls",
            "--select",
            "UnusedMethod,AvoidInterfaceAsMapKey",
            "--format",
            "json",
        ])
        .output()
        .unwrap();
    let results: Vec<serde_json::Value> = serde_json::from_slice(&out.stdout).unwrap();
    assert_eq!(results.len(), 2, "{results:?}");
    assert!(
        results
            .iter()
            .all(|d| d["path"].as_str().unwrap().ends_with("Service.cls"))
    );
    assert!(results.iter().any(|d| d["code"] == "AL417"));
    assert!(
        results
            .iter()
            .any(|d| d["code"] == "AL310" && d["message"].as_str().unwrap().contains("dead"))
    );
    let workspace =
        Workspace::with_selectors(Config::new(&dir), &["AL310".into(), "AL417".into()], &[])
            .unwrap();
    // A manifest limits reported files while callers outside it still resolve.
    std::fs::write(
        dir.join("package.xml"),
        "<Package><types><members>Service</members><name>ApexClass</name></types></Package>",
    )
    .unwrap();
    let check_manifest = |unused: &str| {
        let output = Command::new(env!("CARGO_BIN_EXE_aplint"))
            .current_dir(&dir)
            .args([
                "check",
                ".",
                "--manifest",
                "package.xml",
                "--select",
                "AL310,AL417",
                "--format",
                "json",
            ])
            .output()
            .unwrap();
        let findings: Vec<serde_json::Value> = serde_json::from_slice(&output.stdout).unwrap();
        assert_eq!(findings.len(), 2, "{findings:?}");
        assert!(
            findings
                .iter()
                .all(|d| d["path"].as_str().unwrap().ends_with("Service.cls"))
        );
        assert!(findings.iter().any(|d| d["code"] == "AL417"));
        assert!(
            findings
                .iter()
                .any(|d| d["code"] == "AL310" && d["message"].as_str().unwrap().contains(unused))
        );
    };
    check_manifest("dead");
    let paths = [dir.join("src/Service.cls")];
    let result = workspace.lint(&paths).unwrap();
    assert_eq!(result.files_checked, 1);
    assert_eq!(result.diagnostics.len(), 2);
    assert!(
        result
            .diagnostics
            .iter()
            .any(|d| d.code == "AL310" && d.message.contains("dead"))
    );
    std::fs::write(
        dir.join("other/Caller.cls"),
        "class Caller { void go(){ Service.dead(); } }",
    )
    .unwrap();
    check_manifest("run");
    let updated = workspace.lint(&paths).unwrap();
    assert!(
        updated
            .diagnostics
            .iter()
            .any(|d| d.code == "AL310" && d.message.contains("run"))
    );
    assert!(
        !updated
            .diagnostics
            .iter()
            .any(|d| d.message.contains("dead"))
    );
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn unused_method_excludes_visualforce_controllers() {
    let dir = project("visualforce", "");
    std::fs::write(
        dir.join("sfdx-project.json"),
        r#"{"packageDirectories":[{"path":"src"}]}"#,
    )
    .unwrap();
    std::fs::write(
        dir.join("src/View.page"),
        r#"<apex:page controller="Screen" extensions="First, Second"/>"#,
    )
    .unwrap();
    for class in ["Screen", "First", "Second", "Other"] {
        std::fs::write(
            dir.join(format!("src/{class}.cls")),
            format!("class {class} {{ public void unused() {{}} }}"),
        )
        .unwrap();
    }
    std::fs::write(
        dir.join("src/Caller.cls"),
        "class Caller { Screen a; First b; Second c; Other d; }",
    )
    .unwrap();
    let (found, _) = run(&dir, &dir, &["--select", "AL310"]);
    assert_eq!(found, "Other.cls AL310");
}

#[test]
fn unused_method_keeps_findings_when_an_external_call_is_unresolved() {
    let dir = project("unresolved-call", "");
    std::fs::write(
        dir.join("sfdx-project.json"),
        r#"{"packageDirectories":[{"path":"src"}]}"#,
    )
    .unwrap();
    std::fs::write(
        dir.join("src/Worker.cls"),
        "public class Worker {
            public void run() { ExternalLogger.log(); }
            public void unused() {}
        }",
    )
    .unwrap();
    std::fs::write(
        dir.join("src/Caller.cls"),
        "public class Caller { public void invoke(Worker worker) { worker.run(); } }",
    )
    .unwrap();

    let output = Command::new(env!("CARGO_BIN_EXE_aplint"))
        .current_dir(&dir)
        .args([
            "check",
            "src/Worker.cls",
            "--select",
            "AL310",
            "--format",
            "json",
        ])
        .output()
        .unwrap();
    let findings: Vec<serde_json::Value> = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(findings.len(), 1, "{findings:?}");
    assert_eq!(findings[0]["code"], "AL310");
    assert_eq!(findings[0]["line"], 3);
    assert!(
        findings[0]["message"]
            .as_str()
            .unwrap()
            .contains("'unused'")
    );
}

#[test]
fn unused_method_managed_packages() {
    let dir = project("managed", "");
    let config = dir.join("sfdx-project.json");
    let setup = |deps: &str| {
        std::fs::write(
            &config,
            format!(
                r#"{{"packageDirectories":[{{"path":"src"}}],"plugins":{{"dependencies":{deps}}}}}"#
            ),
        )
        .unwrap()
    };
    std::fs::write(
        dir.join("src/Worker.cls"),
        r#"
        class Worker {
          aa__Thing__c item;
          public void run() {}
          public void unused() {}
          public void takesObject(List<AA__Thing__c> objects) {}
          public void takesClass(aa.Service svc) {}
        }
    "#,
    )
    .unwrap();
    std::fs::write(
        dir.join("src/Caller.cls"),
        "class Caller { void invoke(Worker w) {w.run();} }",
    )
    .unwrap();
    // Incomplete project metadata suppresses AL310 for Worker.
    setup("[]");
    assert_eq!(run(&dir, &dir, &["--select", "AL310"]), ("".into(), 0));
    setup(r#"[{"namespace":"AA"}]"#);
    let output = Command::new(env!("CARGO_BIN_EXE_aplint"))
        .current_dir(&dir)
        .args([
            "check",
            "src/Worker.cls",
            "--select",
            "UnusedMethod",
            "--format",
            "json",
        ])
        .output()
        .unwrap();
    let matches: Vec<serde_json::Value> = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(matches.len(), 1, "{matches:?}");
    assert!(matches[0]["message"].as_str().unwrap().contains("'unused'"));
    setup("[]");
    std::fs::write(
        dir.join("src/aa__Thing__c.object-meta.xml"),
        "<CustomObject/>",
    )
    .unwrap();
    assert_eq!(
        run(&dir, &dir, &["--select", "AL310"]).0,
        "Worker.cls AL310"
    );
}

#[test]
fn regex_file_discovery_and_companion_metadata() {
    let dir = project("regex", "select = ['regex']");
    let write = |name: &str, src: &str| std::fs::write(dir.join("src").join(name), src).unwrap();
    write("notes.md", "blacklist");
    write("binary.dat", "blacklist\0");
    write("Old.XML", "<apiVersion>20.0</apiVersion>");
    write("V.cls", "virtual class V {\nprivate void f() {}\n}");
    assert_eq!(run(&dir, &dir, &[]).0, "Old.XML AL904,notes.md AL903");
    write("V.cls-meta.xml", "<apiVersion>60.0</apiVersion>");
    let args = ["--select", "AL906"];
    assert_eq!(run(&dir, &dir, &args).0, "V.cls AL906");
    write("V.cls-meta.xml", "<apiVersion>61.0</apiVersion>");
    assert!(run(&dir, &dir, &args).0.is_empty());
    std::fs::remove_dir_all(&dir).unwrap();
}

fn builtin_code(code: std::borrow::Cow<'static, str>) -> &'static str {
    let std::borrow::Cow::Borrowed(code) = code else {
        panic!("expected a built-in rule")
    };
    code
}

const CUSTOM: &str = r#"
[[regex]]
name = "NoTodo"
pattern = '(?i)\bTODO\b'
files = ["src/**/*.js", "*.cls"]
message = "Track this work"
severity = "error"
"#;

#[test]
fn custom_regex_validation() {
    for name in [
        "",
        "2foo",
        "a:b",
        "AL999",
        "AL9",
        "Regex",
        "ALL",
        "EmptyCatchBlock",
        "MissingFaultPath",
    ] {
        assert!(parse(&CUSTOM.replace("NoTodo", name)).is_err(), "{name}");
    }
    for (from, to) in [
        ("error", "urgent"),
        ("Track this work", " "),
        ("Track this work", "a\\nb"),
        ("*.cls", "["),
        ("*.cls", ""),
        (r#"["src/**/*.js", "*.cls"]"#, "[]"),
        (r"(?i)\bTODO\b", "["),
        (r"(?i)\bTODO\b", ""),
        ("message", "mesage"),
    ] {
        assert!(parse(&CUSTOM.replace(from, to)).is_err(), "{from} -> {to}");
    }
    assert!(parse(&format!("{CUSTOM}{}", CUSTOM.replace("NoTodo", "notodo"))).is_err());
    assert!(parse("select=['??????']").is_err());
}

#[test]
fn custom_regex_workspace_and_cli() {
    let dir = project(
        "custom",
        &format!(
            "select=['notodo']\nexclude=['legacy']\n[per-file-ignores]\n'ignored.js'=['NoTodo']\n{CUSTOM}"
        ),
    );
    for file in ["deep/demo.js", "ignored.js", "legacy/old.js", "other.txt"] {
        std::fs::write(dir.join("src").join(file), "? TODO todo\r\nTODO").unwrap();
    }
    let cfg = Config::discover(&dir).unwrap();
    let ws = Workspace::new(cfg.clone()).unwrap();
    assert!(ws.rules().is_empty());
    assert_eq!(ws.custom_rules().len(), 1);
    let report = ws.lint(&[dir.join("src")]).unwrap();
    assert_eq!(
        report
            .diagnostics
            .iter()
            .map(|d| (d.line, d.column))
            .collect::<Vec<_>>(),
        [(1, 3), (1, 8), (2, 1)]
    );
    for d in &report.diagnostics {
        assert!(d.path.ends_with("demo.js"));
        assert_eq!(d.code, "NoTodo");
        assert_eq!(d.rule, "NoTodo");
        assert_eq!(d.category, "regex");
        assert_eq!(d.message, "Track this work");
        assert_eq!(d.severity, aplint::diagnostic::Severity::Error);
    }
    let lint = ws.linter();
    let apex = lint.lint(
        "A.cls",
        "// aplint-disable-next-line NoTodo\n// TODO\n// TODO NOPMD\n// TODO",
    );
    assert_eq!(apex.len(), 1);
    assert_eq!(apex[0].line, 4);
    assert!(lint.lint("demo.js", "TODO").is_empty());
    for (select, ignore, count) in [
        ("regex", "AL9", 1),
        ("ALL", "regex", 0),
        ("AL901", "AL902", 0),
        ("regex", "notodo", 0),
    ] {
        let selected =
            Workspace::with_selectors(cfg.clone(), &[select.into()], &[ignore.into()]).unwrap();
        assert_eq!(selected.custom_rules().len(), count);
    }
    let cli = |args: &[&str], status| {
        let output = Command::new(env!("CARGO_BIN_EXE_aplint"))
            .current_dir(&dir)
            .args(args)
            .output()
            .unwrap();
        assert_eq!(output.status.code(), Some(status), "{output:?}");
        String::from_utf8(output.stdout).unwrap()
    };
    let listing = cli(&["rules"], 0);
    assert_eq!(listing.lines().count(), 2);
    assert_eq!(listing.lines().next(), Some("regex"));
    assert!(listing.contains("NoTodo"));
    assert!(lint.has_text_rules_for(&dir.join("src/a.js")));
    assert!(!lint.has_text_rules_for(&dir.join("a.js")));
    let builtin = cli(&["rules", "--select", "AL401"], 0);
    assert_eq!(builtin.lines().count(), 2);
    assert!(builtin.contains("EmptyCatchBlock"));
    let rules: serde_json::Value =
        serde_json::from_str(&cli(&["rules", "--format", "json"], 0)).unwrap();
    assert_eq!(rules[0]["code"], "NoTodo");
    let sarif: serde_json::Value =
        serde_json::from_str(&cli(&["check", "src", "--format", "sarif"], 1)).unwrap();
    let run = &sarif["runs"][0];
    assert_eq!(run["tool"]["driver"]["rules"][0]["id"], "NoTodo");
    assert_eq!(run["results"][0]["ruleIndex"], 0);
    assert_eq!(run["results"][0]["level"], "error");
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn custom_regex_default_and_builtin_together() {
    let config = parse(&format!(
        "select=['AL901','NoTodo']\n{}",
        CUSTOM.replace("severity = \"error\"", "")
    ))
    .unwrap();
    let ws = Workspace::new(config).unwrap();
    let found = ws.linter().lint("X.cls", "// TODO  \n");
    assert_eq!(found.len(), 2);
    assert_eq!(found[0].severity, aplint::diagnostic::Severity::Warning);
    assert_eq!(found[1].code, "AL901");
    let sarif = aplint::sarif::workspace_report(&found, &ws);
    assert_eq!(sarif["runs"][0]["results"][0]["ruleIndex"], 1);
}

#[test]
fn custom_regex_allows_names_outside_reserved_code_prefix() {
    for name in ["AllowList", "QA2Check"] {
        parse(&CUSTOM.replace("NoTodo", name)).unwrap();
    }
}

#[test]
fn custom_regex_multiple_rules_and_config_ignore() {
    let other = CUSTOM
        .replace("NoTodo", "Team_Fix-2")
        .replace("TODO", "FIXME");
    let config = parse(&format!("{CUSTOM}{other}")).unwrap();
    let ws = Workspace::new(config).unwrap();
    assert_eq!(ws.custom_rules().len(), 2);
    let found = ws.linter().lint("X.cls", "// FIXME TODO");
    assert_eq!(found[0].code, "Team_Fix-2");
    assert_eq!(found[1].code, "NoTodo");

    // Findings appear in the opposite order to the custom rule descriptors.
    let sarif = aplint::sarif::workspace_report(&found, &ws);
    let run = &sarif["runs"][0];
    for result in run["results"].as_array().unwrap() {
        let index = result["ruleIndex"].as_u64().unwrap() as usize;
        assert_eq!(
            run["tool"]["driver"]["rules"][index]["id"],
            result["ruleId"]
        );
    }

    let config = parse(&format!("ignore=['NoTodo']\n{CUSTOM}{other}")).unwrap();
    let ws = Workspace::with_selectors(config, &["ALL".into()], &[]).unwrap();
    assert_eq!(ws.custom_rules().len(), 1);
    assert_eq!(ws.custom_rules()[0].name, "Team_Fix-2");
}
