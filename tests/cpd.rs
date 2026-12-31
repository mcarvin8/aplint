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

#[test]
fn scripts_are_case_sensitive_and_scanned_separately() {
    let temp = tempfile::tempdir().unwrap();
    let dir = temp.path();
    let source = "const value = 'Hello';";
    for name in ["A.js", "B.ts", "C.tsx", "D.jsx", "E.cls"] {
        fs::write(dir.join(name), source).unwrap();
    }
    fs::write(dir.join("F.mjs"), "const Value = 'Hello';").unwrap();
    fs::write(dir.join("G.cjs"), "const value = 'hello';").unwrap();
    for lang in ["javascript", "typescript", "apex"] {
        scan(dir, &["--language", lang, "--minimum-tokens", "5"], 0);
    }
    fs::write(
        dir.join("F.mjs"),
        "// CPD-OFF\nconst value='Hello';\n/* CPD-ON */ const value='Hello';",
    )
    .unwrap();
    fs::write(dir.join("G.cjs"), source).unwrap();
    let text = scan(dir, &["--language", "js", "--minimum-tokens", "5"], 1);
    assert!(
        text.contains("DetectCopyPasteForJavascript: 5 tokens in 3 locations"),
        "{text}"
    );
    assert!(text.contains("F.mjs:3:14-3:34"), "{text}");
    scan(
        dir,
        &[
            "--language",
            "typescript",
            "--minimum-tokens",
            "5",
            "A.js",
            "B.ts",
        ],
        0,
    );
    scan(dir, &["--language", "jsx"], 2);
}

#[test]
fn typescript_bundle_manifest() {
    let temp = tempfile::tempdir().unwrap();
    let dir = temp.path();
    for name in ["alpha", "beta", "gamma"] {
        let folder = dir.join("lwc").join(name);
        fs::create_dir_all(&folder).unwrap();
        fs::write(
            folder.join(format!("{name}.ts")),
            "const name: string = 'Example';",
        )
        .unwrap();
    }
    fs::write(dir.join("scope.xml"),"<Package><types><members>alpha</members><members>gamma</members><name>LightningComponentBundle</name></types></Package>").unwrap();
    let text = scan(
        dir,
        &[
            "--language",
            "ts",
            "--minimum-tokens",
            "7",
            "--manifest",
            "scope.xml",
        ],
        1,
    );
    assert!(
        text.contains("DetectCopyPasteForTypescript: 7 tokens in 2 locations"),
        "{text}"
    );
    assert!(text.contains("alpha.ts:1:1-1:32"));
    assert!(text.contains("gamma.ts:1:1-1:32"));
    assert!(!text.contains("beta.ts"));
    let json = scan(
        dir,
        &[
            "--language",
            "typescript",
            "--minimum-tokens",
            "7",
            "--format",
            "json",
        ],
        1,
    );
    let groups: Value = serde_json::from_str(&json).unwrap();
    assert_eq!(groups[0]["locations"].as_array().unwrap().len(), 3);
}

#[test]
fn html_groups_use_node_names_and_original_tag_spans() {
    let temp = tempfile::tempdir().unwrap();
    let dir = temp.path();
    for ext in [
        "html", "htm", "xhtml", "xht", "shtml", "cmp", "xml", "page", "js",
    ] {
        fs::write(
            dir.join(format!("card.{ext}")),
            format!("<div id='{ext}'>Hi</div>"),
        )
        .unwrap();
    }
    let out = scan(dir, &["--language", "html", "--minimum-tokens", "4"], 1);
    assert!(
        out.contains("DetectCopyPasteForHtml: 4 tokens in 6 locations"),
        "{out}"
    );
    assert!(out.contains("card.html:1:1-1:24"), "{out}");
    assert!(out.contains("card.cmp:1:1-1:23"), "{out}");
    scan(dir, &["--language", "html", "--minimum-tokens", "5"], 0);
    scan(
        dir,
        &[
            "card.xml",
            "card.html",
            "--language",
            "html",
            "--minimum-tokens",
            "4",
        ],
        0,
    );
}

#[test]
fn html_manifest_matches_only_lightning_templates() {
    let temp = tempfile::tempdir().unwrap();
    let dir = temp.path();
    for file in [
        "lwc/card/alternate.html",
        "aura/Panel/Panel.cmp",
        "lwc/other/other.html",
        "aura/Panel/other.cmp",
        "aura/Panel/Panel.html",
        "lwc/card/card.cmp",
        "lwc/__tests__/test.html",
    ] {
        let path = dir.join(file);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, "<div><!-- example -->\n</div>").unwrap();
    }
    fs::write(dir.join("scope.xml"),"<Package><types><members>card</members><members>__tests__</members><name>LightningComponentBundle</name></types><types><members>Panel</members><name>AuraDefinitionBundle</name></types></Package>").unwrap();
    let out = scan(
        dir,
        &[
            "--language",
            "html",
            "--manifest",
            "scope.xml",
            "--minimum-tokens",
            "5",
        ],
        1,
    );
    assert!(out.contains("5 tokens in 2 locations"), "{out}");
    assert!(out.contains("alternate.html"));
    assert!(out.contains("Panel.cmp"));
}

#[test]
fn visualforce_pages_components_and_manifests() {
    let temp = tempfile::tempdir().unwrap();
    let dir = temp.path();
    let source = r#"<apex:outputText value="{!Account.Name}"/>"#;
    for file in [
        "Card.page",
        "Panel.component",
        "Card.component",
        "Panel.page",
        "A.page-meta.xml",
        "A.cmp",
        "A.html",
    ] {
        fs::write(dir.join(file), source).unwrap();
    }
    fs::write(dir.join("Other.page"), source.replace("Name", "Phone")).unwrap();
    let args = ["--language", "visualforce", "--minimum-tokens", "12"];
    let text = scan(dir, &args, 1);
    assert!(
        text.contains("DetectCopyPasteForVisualforce: 12 tokens in 4 locations"),
        "{text}"
    );
    scan(
        dir,
        &["--language", "visualforce", "--minimum-tokens", "13"],
        0,
    );
    scan(
        dir,
        &[
            "--language",
            "visualforce",
            "--minimum-tokens",
            "12",
            "Card.page",
            "A.html",
        ],
        0,
    );
    for (file, kind, name) in [
        ("page.xml", "ApexPage", "card"),
        ("component.xml", "ApexComponent", "Panel"),
        ("all.xml", "ApexPage", "*"),
    ] {
        fs::write(
            dir.join(file),
            format!(
                "<Package><types><members>{name}</members><name>{kind}</name></types></Package>"
            ),
        )
        .unwrap();
    }
    let mut scoped = args.to_vec();
    scoped.extend(["--manifest", "page.xml"]);
    scan(dir, &scoped, 0);
    scoped.extend(["--manifest", "component.xml", "--format", "json"]);
    let report: Value = serde_json::from_str(&scan(dir, &scoped, 1)).unwrap();
    let sites = report[0]["locations"].as_array().unwrap();
    assert_eq!(sites.len(), 2);
    for (site, file) in sites.iter().zip(["Card.page", "Panel.component"]) {
        assert!(Path::new(site["path"].as_str().unwrap()).ends_with(file));
        assert_eq!(site["start_column"], 1);
        assert_eq!(site["end_column"], source.len() + 1);
    }
    let mut wildcard = args.to_vec();
    wildcard.extend(["--manifest", "all.xml"]);
    let text = scan(dir, &wildcard, 1);
    assert!(text.contains("2 locations") && !text.contains(".component"));
}

#[test]
fn xml_scans_only_xml_and_preserves_metadata_values() {
    let temp = tempfile::tempdir().unwrap();
    let dir = temp.path();
    for file in ["a.xml", "b.flow-meta.xml", "c.html", "d.page", "e.flow"] {
        fs::write(dir.join(file), "<label>Hi</label>").unwrap();
    }
    fs::write(dir.join("other.xml"), "<label>hi</label>").unwrap();
    let out = scan(dir, &["--language", "xml", "--minimum-tokens", "8"], 1);
    assert!(
        out.contains("DetectCopyPasteForXml: 8 tokens in 2 locations"),
        "{out}"
    );
    assert!(out.contains("a.xml:1:1-1:18"));
    assert!(out.contains("b.flow-meta.xml:1:1-1:18"));
    scan(dir, &["--language", "xml", "--minimum-tokens", "9"], 0);
    scan(
        dir,
        &[
            "--language",
            "xml",
            "--minimum-tokens",
            "8",
            "a.xml",
            "c.html",
        ],
        0,
    );
    scan(dir, &["--minimum-tokens", "8"], 0);
}

#[test]
fn xml_manifest_uses_sidecar_owners() {
    let temp = tempfile::tempdir().unwrap();
    let dir = temp.path();
    let owners = [
        ("ApexClass", "Card", "Card.cls-meta.xml"),
        ("ApexTrigger", "Update", "Update.trigger-meta.xml"),
        ("Flow", "Route", "Route.flow-meta.xml"),
        (
            "LightningComponentBundle",
            "card",
            "lwc/card/card.js-meta.xml",
        ),
        (
            "AuraDefinitionBundle",
            "Panel",
            "aura/Panel/Panel.cmp-meta.xml",
        ),
        ("PermissionSet", "Seller", "Seller.permissionset-meta.xml"),
        ("Profile", "Agent", "Agent.profile-meta.xml"),
        ("ApexPage", "View", "View.page-meta.xml"),
        ("ApexComponent", "Widget", "Widget.component-meta.xml"),
    ];
    let mut xml = String::from("<Package>");
    for (kind, name, file) in owners {
        let path = dir.join(file);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, "<status>Active</status>").unwrap();
        xml.push_str(&format!(
            "<types><members>{name}</members><name>{kind}</name></types>"
        ));
    }
    xml.push_str("</Package>");
    fs::write(dir.join("scope.xml"), xml).unwrap();
    fs::write(dir.join("Other.cls-meta.xml"), "<status>Active</status>").unwrap();
    let out = scan(
        dir,
        &[
            "--language",
            "xml",
            "--minimum-tokens",
            "8",
            "--manifest",
            "scope.xml",
            "--format",
            "json",
        ],
        1,
    );
    let report: Value = serde_json::from_str(&out).unwrap();
    let sites = report[0]["locations"].as_array().unwrap();
    assert_eq!(sites.len(), owners.len());
    for (_, _, file) in owners {
        assert!(
            sites
                .iter()
                .any(|site| Path::new(site["path"].as_str().unwrap()).ends_with(file)),
            "{file}"
        );
    }
}

#[test]
fn all_languages_matches_the_six_independent_scans() {
    let temp = tempfile::tempdir().unwrap();
    let dir = temp.path();
    let cases = [
        ("apex", "cls", "Integer x = 1;"),
        ("javascript", "js", "const x = 1;"),
        ("typescript", "ts", "const x = 1;"),
        ("html", "html", "<p>Hello</p>"),
        ("visualforce", "page", "<p>Hello</p>"),
        ("xml", "xml", "<p>Hello</p>"),
    ];
    for (_, ext, source) in cases {
        fs::write(dir.join(format!("a.{ext}")), source).unwrap();
    }
    // Several languages have identical token sequences, but no same-language copies.
    let args = [
        "--language",
        "all",
        "--minimum-tokens",
        "4",
        "--format",
        "json",
    ];
    assert_eq!(scan(dir, &args, 0).trim(), "[]");
    for (_, ext, source) in cases {
        fs::write(dir.join(format!("b.{ext}")), source).unwrap();
    }
    fs::write(dir.join("other.txt"), "const x = 1;").unwrap();
    let mut combined = args.to_vec();
    combined.extend([".", "a.js", "other.txt"]);
    let report: Vec<Value> = serde_json::from_str(&scan(dir, &combined, 1)).unwrap();
    assert_eq!(report.len(), cases.len());
    assert!(
        report
            .windows(2)
            .all(|w| w[0]["tokens"].as_u64() >= w[1]["tokens"].as_u64())
    );
    for (language, _, _) in cases {
        let mut single = args;
        single[1] = language;
        let mut expected: Vec<Value> = serde_json::from_str(&scan(dir, &single, 1)).unwrap();
        assert_eq!(expected.len(), 1);
        assert!(expected[0].get("language").is_none());
        expected[0]["language"] = json!(language);
        assert!(report.contains(&expected[0]), "{language}: {report:?}");
    }
    let text = scan(
        dir,
        &["--language", "all", "--minimum-tokens", "4", "--exit-zero"],
        0,
    );
    assert!(text.contains("Found 6 duplicate block(s)."));
    assert!(text.contains("DetectCopyPasteForJavascript: 5 tokens"));
    assert!(text.contains("DetectCopyPasteForTypescript: 5 tokens"));
    assert!(!text.contains("DetectCopyPasteForAll"));
}

#[test]
fn all_languages_applies_manifest_and_excludes_to_each_batch() {
    let temp = tempfile::tempdir().unwrap();
    let dir = temp.path();
    for name in ["A", "B", "Other"] {
        fs::write(dir.join(format!("{name}.cls")), "Integer x = 1;").unwrap();
        fs::write(dir.join(format!("{name}.cls-meta.xml")), "<a>Active</a>").unwrap();
    }
    fs::write(dir.join("scope.xml"),"<Package><types><members>A</members><members>B</members><name>ApexClass</name></types></Package>").unwrap();
    let args = [
        "--language",
        "all",
        "--minimum-tokens",
        "5",
        "--manifest",
        "scope.xml",
    ];
    let text = scan(dir, &args, 1);
    assert!(text.contains("DetectCopyPasteForXml: 8 tokens in 2 locations"));
    assert!(text.contains("DetectCopyPasteForApex: 5 tokens in 2 locations"));
    assert!(!text.contains("Other"));
    fs::write(dir.join("aplint.toml"), "exclude = ['**/B.*']").unwrap();
    scan(dir, &args, 0);
    scan(dir, &["--language", "all", "--exit-zero", "missing"], 1);
}
