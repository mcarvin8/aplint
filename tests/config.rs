//! `aplint.toml`: parsing, path patterns, rule options and the CLI.

use aplint::{Linter, config::Config, rules};
use std::path::{Path, PathBuf};
use std::process::Command;

fn parse(src: &str) -> anyhow::Result<Config> {
    Config::parse(src, Path::new("/proj"))
}

fn codes(cfg: &Config, src: &str) -> Vec<&'static str> {
    Linter::with_options(rules::all(), cfg.options.clone())
        .lint("Test.cls", src)
        .into_iter()
        .map(|d| d.code)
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
    assert!(test.contains(&"AL108") && test.contains(&"AL303"));
    assert!(!test.contains(&"AL401"));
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

    std::fs::write(dir.join("aplint.toml"), "select = ['AL9']").unwrap();
    let out = Command::new(env!("CARGO_BIN_EXE_aplint"))
        .current_dir(&dir)
        .args(["check", "src"])
        .output()
        .unwrap();
    assert_eq!(out.status.code(), Some(1));
    let err = String::from_utf8_lossy(&out.stderr);
    assert!(
        err.contains("aplint.toml") && err.contains("unknown rule selector 'AL9'"),
        "{err}"
    );
    std::fs::remove_dir_all(&dir).unwrap();
}

/// Every score in `tests/fixtures/cognitive`, as PMD 7.30.0 reports it with
/// both thresholds at 1 (the class's "highest" of no methods aside).
#[test]
fn cognitive_complexity_scores_match_pmd() {
    let cfg =
        parse("[rules.CognitiveComplexity]\nmethodReportLevel = 1\nclassReportLevel = 1").unwrap();
    for file in ["Scores.cls", "Scores.trigger"] {
        let dir = Path::new("tests/fixtures/cognitive");
        let src = std::fs::read_to_string(dir.join(file)).unwrap();
        let want = std::fs::read_to_string(dir.join(format!("{file}.expected"))).unwrap();
        let mut got: Vec<(usize, String)> = Linter::with_options(rules::all(), cfg.options.clone())
            .lint(file, &src)
            .into_iter()
            .filter(|d| d.code == "AL304")
            .map(|d| (d.line, d.message))
            .collect();
        got.sort();
        let got: Vec<String> = got.into_iter().map(|(l, m)| format!("{l}: {m}")).collect();
        let want: Vec<&str> = want.lines().collect();
        assert_eq!(got, want, "{file}");
    }

    // Defaults: methods at 15, classes at 50.
    let ifs = "if (a) { } ".repeat(15);
    let src = format!("class A {{ void m() {{ {ifs} }} }}");
    let cfg = parse("").unwrap();
    assert_eq!(
        codes(&cfg, &src).iter().filter(|c| **c == "AL304").count(),
        1
    );
}
