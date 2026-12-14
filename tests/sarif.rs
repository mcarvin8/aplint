//! SARIF output and character columns.

use aplint::{Linter, rules, sarif::to_sarif};

#[test]
fn columns_count_characters() {
    // `é` is two bytes; the column must count it once.
    let src = "class A { void m() { String s = 'héllo'; try { x(); } catch (Exception e) { } } }";
    let d = Linter::new(rules::all())
        .lint("A.cls", src)
        .into_iter()
        .find(|d| d.code == "AL401")
        .unwrap();
    let at: String = src.chars().skip(d.column - 1).take(5).collect();
    assert_eq!(at, "catch");
}

#[test]
fn sarif_log() {
    let all = rules::all();
    let linter = Linter::new(all.clone());
    let src = "class A {\n  void m() { try { x(); } catch (Exception e) { } }\n}";
    let diags = linter.lint("./src/My Classes\\A.cls", src);
    let log = to_sarif(&diags, linter.rules());

    assert_eq!(log["version"], "2.1.0");
    let run = &log["runs"][0];
    let driver = &run["tool"]["driver"];
    assert_eq!(driver["name"], "aplint");
    assert_eq!(driver["version"], env!("CARGO_PKG_VERSION"));
    assert_eq!(driver["rules"].as_array().unwrap().len(), all.len());

    let results = run["results"].as_array().unwrap();
    assert_eq!(results.len(), diags.len());
    let r = results.iter().find(|r| r["ruleId"] == "AL401").unwrap();
    // ruleIndex points at the rule's descriptor.
    let rule = &driver["rules"][r["ruleIndex"].as_u64().unwrap() as usize];
    assert_eq!(rule["id"], "AL401");
    assert_eq!(rule["name"], "EmptyCatchBlock");
    assert_eq!(
        rule["helpUri"],
        "https://docs.pmd-code.org/latest/pmd_rules_apex_errorprone.html#emptycatchblock"
    );
    assert_eq!(r["level"], rule["defaultConfiguration"]["level"]);
    let loc = &r["locations"][0]["physicalLocation"];
    assert_eq!(loc["artifactLocation"]["uri"], "src/My%20Classes/A.cls");
    assert_eq!(loc["region"]["startLine"], 2);
    assert!(loc["region"]["startColumn"].as_u64().unwrap() > 1);
}

#[test]
fn sarif_levels() {
    let log = to_sarif(&[], &rules::all());
    let levels: Vec<String> = log["runs"][0]["tool"]["driver"]["rules"]
        .as_array()
        .unwrap()
        .iter()
        .map(|r| {
            r["defaultConfiguration"]["level"]
                .as_str()
                .unwrap()
                .to_string()
        })
        .collect();
    for l in ["error", "warning", "note"] {
        assert!(levels.iter().any(|x| x == l), "no rule at level {l}");
    }
    assert!(log["runs"][0]["results"].as_array().unwrap().is_empty());
}
