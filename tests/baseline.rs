use aplint::{Workspace, config::Config};
use serde_json::{Value, json};
use std::{fs, path::Path, process::Command};

fn cli(root: &Path, args: &[&str], status: i32) -> String {
    let out = Command::new(env!("CARGO_BIN_EXE_aplint"))
        .current_dir(root)
        .arg("check")
        .args(args)
        .output()
        .unwrap();
    assert_eq!(out.status.code(), Some(status), "{out:?}");
    String::from_utf8(out.stdout).unwrap()
}

const RULE: &str = r#"
select = ["Secret"]
[[regex]]
name = "Secret"
pattern = "TOKEN"
files = ["*.txt", "*.json"]
message = "Remove the secret"
"#;

#[test]
fn cli_new_only_and_refresh() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    fs::write(root.join("aplint.toml"), RULE).unwrap();
    let file = root.join("source.txt");
    fs::write(&file, "TOKEN abc\nTOKEN abc\n").unwrap();
    let baseline = root.join("aplint-baseline.json");
    assert_eq!(cli(root, &[".", "--generate-baseline"], 0), "");
    let snapshot = fs::read_to_string(&baseline).unwrap();
    assert!(!snapshot.contains("TOKEN"));
    assert!(!snapshot.contains("Remove the secret"));
    assert_eq!(
        serde_json::from_str::<Value>(&snapshot).unwrap()["files"]["source.txt"]
            .as_array()
            .unwrap()
            .len(),
        2
    );
    let check = ["--baseline", "aplint-baseline.json", "--format", "json"];
    assert_eq!(cli(root, &check, 0).trim(), "[]");
    fs::write(
        &file,
        "header\r\nTOKEN abc\r\nTOKEN abc\r\nTOKEN abc\r\nTOKEN xyz\r\n",
    )
    .unwrap();
    let found: Value = serde_json::from_str(&cli(root, &check, 1)).unwrap();
    assert_eq!(found.as_array().unwrap().len(), 2);
    assert_eq!(found[0]["line"], 4);
    assert_eq!(found[1]["line"], 5);
    let sarif: Value = serde_json::from_str(&cli(
        root,
        &[
            "--baseline",
            "aplint-baseline.json",
            "--format",
            "sarif",
            "--exit-zero",
        ],
        0,
    ))
    .unwrap();
    assert_eq!(sarif["runs"][0]["results"].as_array().unwrap().len(), 2);
    assert_eq!(fs::read_to_string(&baseline).unwrap(), snapshot);
    fs::write(&file, "TOKEN abc\n").unwrap();
    assert_eq!(cli(root, &check, 0).trim(), "[]");
    cli(root, &["--generate-baseline"], 0);
    fs::write(&file, "TOKEN abc\nTOKEN abc\n").unwrap();
    assert!(cli(root, &["--baseline", "aplint-baseline.json"], 1).contains("source.txt:2:1"));
    cli(
        root,
        &["--baseline", "aplint-baseline.json", "--generate-baseline"],
        2,
    );
}

#[test]
fn portable_snapshot_skips_itself_and_respects_ignores() {
    let first = tempfile::tempdir().unwrap();
    let second = tempfile::tempdir().unwrap();
    let cfg = format!("{RULE}\n[per-file-ignores]\n'ignored.txt'=['Secret']")
        .replace("TOKEN", "TOKEN|fingerprint");
    for root in [first.path(), second.path()] {
        fs::create_dir(root.join("sub")).unwrap();
        fs::write(root.join("sub/file.txt"), "TOKEN").unwrap();
        fs::write(root.join("ignored.txt"), "TOKEN").unwrap();
        fs::write(root.join("aplint.toml"), &cfg).unwrap();
    }
    cli(first.path(), &["--generate-baseline", "known.json"], 0);
    let snapshot = fs::read_to_string(first.path().join("known.json")).unwrap();
    assert!(snapshot.contains("sub/file.txt"));
    assert!(!snapshot.contains("ignored.txt"));
    let root = second.path();
    fs::write(root.join("known.json"), &snapshot).unwrap();
    cli(root, &[".", "--baseline", "known.json"], 0);
    cli(root, &[".", "--generate-baseline", "known.json"], 0);
    assert_eq!(
        fs::read_to_string(root.join("known.json")).unwrap(),
        snapshot
    );
    cli(&root.join("sub"), &[".", "--baseline", "../known.json"], 0);
    fs::rename(root.join("sub/file.txt"), root.join("new.txt")).unwrap();
    assert!(cli(root, &["--baseline", "known.json"], 1).contains("new.txt"));
}

#[test]
fn workspace_tracks_rule_and_message() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    let path = root.join("known.json");
    let file = root.join("file.txt");
    fs::write(&file, "TOKEN").unwrap();
    let ws = |s: &str| Workspace::new(Config::parse(s, root).unwrap()).unwrap();
    let files = [file];
    assert_eq!(
        ws(RULE)
            .generate_baseline(&files, &path)
            .unwrap()
            .diagnostics
            .len(),
        1
    );
    for (cfg, n) in [
        (RULE.replace("Secret", "Other"), 1),
        (RULE.replace("Remove", "Avoid"), 1),
        (format!("{RULE}\nseverity='error'"), 0),
    ] {
        assert_eq!(
            ws(&cfg)
                .lint_with_baseline(&files, &path)
                .unwrap()
                .diagnostics
                .len(),
            n
        );
    }
    assert_eq!(ws(RULE).lint(&files).unwrap().diagnostics.len(), 1);
}

#[test]
fn invalid_inputs_do_not_overwrite_files() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    let path = root.join("known.json");
    let ws = Workspace::new(Config::new(root)).unwrap();
    assert!(ws.lint_with_baseline(&[root], &path).is_err());
    for data in [
        json!({}),
        json!({"version":2,"files":{}}),
        json!({"version":1,"files":{"x":[{"rule":"AL401","fingerprint":"z".repeat(64)}]}}),
        json!({"version":1,"files":{"x":[{"rule":"","fingerprint":"0".repeat(64)}]}}),
        json!({"version":1,"files":{"x":[{"rule":"AL401","fingerprint":"0"}]}}),
    ] {
        fs::write(&path, data.to_string()).unwrap();
        assert!(ws.lint_with_baseline(&[root], &path).is_err());
        assert!(ws.generate_baseline(&[root], &path).is_err());
        assert_eq!(fs::read_to_string(&path).unwrap(), data.to_string());
    }
    fs::write(&path, r#"{"version":1,"files":{}}"#).unwrap();
    let missing = root.join("missing");
    assert_eq!(ws.lint(&[&missing]).unwrap().files_checked, 0);
    assert!(ws.generate_baseline(&[&missing], &path).is_err());
    fs::write(root.join("bad.cls"), [0xff]).unwrap();
    assert!(ws.generate_baseline(&[root], &path).is_err());
    assert!(ws.lint_with_baseline(&[root], &path).is_err());
    assert_eq!(
        fs::read_to_string(&path).unwrap(),
        r#"{"version":1,"files":{}}"#
    );
}

#[test]
fn apex_and_flow_share_a_baseline_across_partial_scans() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    let path = root.join("baseline.json");
    let apex = root.join("Sample.cls");
    let flow = root.join("Sample.flow-meta.xml");
    let src = "public class Sample { void m() { try {} catch(Exception e) {} } }";
    fs::write(&apex, src).unwrap();
    fs::write(&flow, include_str!("fixtures/rules/AL705.flow-meta.xml")).unwrap();
    let cfg = Config::parse("select=['AL401','AL705','AL310']", root).unwrap();
    let ws = Workspace::new(cfg).unwrap();
    let full = ws.generate_baseline(&[root], &path).unwrap();
    for code in ["AL401", "AL705"] {
        assert!(full.diagnostics.iter().any(|d| d.code == code));
    }
    let snapshot = fs::read(&path).unwrap();
    ws.generate_baseline(&[&flow, &apex], &path).unwrap();
    assert_eq!(fs::read(&path).unwrap(), snapshot);
    fs::write(&apex, format!("\n{src}")).unwrap();
    for file in [&apex, &flow] {
        assert!(
            ws.lint_with_baseline(&[file], &path)
                .unwrap()
                .diagnostics
                .is_empty()
        );
    }
    fs::write(&apex, src.replace("Exception e", "Exception other")).unwrap();
    assert!(
        ws.lint_with_baseline(&[&apex], &path)
            .unwrap()
            .diagnostics
            .iter()
            .any(|d| d.code == "AL401")
    );
    assert_eq!(fs::read(&path).unwrap(), snapshot);
}

#[test]
fn empty_baseline_skips_binary_files_and_reports_first_finding() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    let path = root.join("baseline.json");
    let file = root.join("binary.txt");
    fs::write(&file, "TOKEN\0").unwrap();
    let ws = Workspace::new(Config::parse(RULE, root).unwrap()).unwrap();
    assert!(
        ws.generate_baseline(&[root], &path)
            .unwrap()
            .diagnostics
            .is_empty()
    );
    let saved: Value = serde_json::from_slice(&fs::read(&path).unwrap()).unwrap();
    assert_eq!(saved, json!({"version":1,"files":{}}));
    fs::write(file, "TOKEN").unwrap();
    assert_eq!(
        ws.lint_with_baseline(&[root], &path)
            .unwrap()
            .diagnostics
            .len(),
        1
    );
}
