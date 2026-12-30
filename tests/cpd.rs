use serde_json::{Value, json};
use std::{fs, path::Path, process::Command};

fn scan(dir: &Path, args: &[&str], exit: i32) -> String {
    let out = Command::new(env!("CARGO_BIN_EXE_aplint"))
        .current_dir(dir)
        .arg("cpd")
        .args(args)
        .output()
        .unwrap();
    assert_eq!(out.status.code(), Some(exit), "{out:?}");
    String::from_utf8(out.stdout).unwrap()
}

#[test]
fn coordinates_comments_scope_and_threshold() {
    let temp = tempfile::tempdir().unwrap();
    let dir = temp.path();
    fs::write(dir.join("A.cls"), "// header\r\n  Integer a = 'X // y';").unwrap();
    fs::write(
        dir.join("B.trigger"),
        "/*\u{2603}*/ INTEGER /*a*/ A=\n'x // Y';",
    )
    .unwrap();
    fs::write(dir.join("C.js"), "Integer a='x // y';").unwrap();
    let out = scan(
        dir,
        &[
            ".",
            "B.trigger",
            "C.js",
            "--minimum-tokens",
            "5",
            "--format",
            "json",
        ],
        1,
    );
    let groups: Value = serde_json::from_str(&out).unwrap();
    assert_eq!(groups.as_array().unwrap().len(), 1);
    assert_eq!(groups[0]["tokens"], 5);
    let sites = groups[0]["locations"].as_array().unwrap();
    assert_eq!(sites.len(), 2);
    for (site, name, coords) in [
        (&sites[0], "A.cls", [2, 3, 2, 24]),
        (&sites[1], "B.trigger", [1, 7, 2, 10]),
    ] {
        assert!(Path::new(site["path"].as_str().unwrap()).ends_with(name));
        assert_eq!(
            json!([
                site["start_line"],
                site["start_column"],
                site["end_line"],
                site["end_column"]
            ]),
            json!(coords)
        );
    }
    scan(dir, &["--minimum-tokens", "6"], 0);
    scan(dir, &["--minimum-tokens", "0"], 2);
    scan(dir, &["A.cls", "./A.cls", "--minimum-tokens", "1"], 0);
    let text = scan(dir, &["--minimum-tokens", "5", "--exit-zero"], 0);
    assert!(text.contains("DetectCopyPasteForApex: 5 tokens in 2 locations"));
    assert!(text.contains("B.trigger:1:7-2:10"));
    fs::write(
        dir.join("scope.xml"),
        "<Package><types><members>A</members><name>ApexClass</name></types></Package>",
    )
    .unwrap();
    scan(
        dir,
        &["--minimum-tokens", "5", "--manifest", "scope.xml"],
        0,
    );
    fs::write(
        dir.join("triggers.xml"),
        "<Package><types><members>B</members><name>ApexTrigger</name></types></Package>",
    )
    .unwrap();
    scan(
        dir,
        &[
            "--minimum-tokens",
            "5",
            "--manifest",
            "scope.xml",
            "--manifest",
            "triggers.xml",
        ],
        1,
    );
    fs::write(dir.join("aplint.toml"), "exclude = ['**/*.trigger']").unwrap();
    scan(dir, &["--minimum-tokens", "5"], 0);
    scan(dir, &["--minimum-tokens", "5", "--isolated"], 1);
}

#[test]
fn default_and_same_file() {
    let temp = tempfile::tempdir().unwrap();
    let path = temp.path().join("A.cls");
    for n in [99, 100] {
        let block = (0..n).map(|i| format!("v{i} ")).collect::<String>();
        fs::write(&path, format!("{block}{block}")).unwrap();
        scan(temp.path(), &[], i32::from(n == 100));
    }
}

#[test]
fn lexical_boundaries_and_suppressions() {
    let temp = tempfile::tempdir().unwrap();
    let dir = temp.path();
    let block = r"System.runAs(x) { if (x >= .5D) x++; }";
    fs::write(
        dir.join("A.cls"),
        format!("// CPD-OFF\n{block}\n/* CPD-ON */ {block}"),
    )
    .unwrap();
    fs::write(dir.join("B.cls"), format!("{block} /* CPD-OFF */ {block}")).unwrap();
    let out = scan(dir, &["--minimum-tokens", "10"], 1);
    assert!(out.contains("16 tokens in 2 locations"), "{out}");
    assert!(out.contains("A.cls:3:14-"), "{out}");
}
