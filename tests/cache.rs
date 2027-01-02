//! Cached scans must produce the same output and exit status as a fresh CLI.
use std::{
    fs,
    path::Path,
    process::{Command, Output},
};

fn check(root: &Path, args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_aplint"))
        .current_dir(root)
        .args(["check", ".", "--format", "json", "--stats"])
        .args(args)
        .output()
        .unwrap()
}

fn compare(root: &Path, args: &[&str], stats: &str) -> String {
    let fresh = check(root, args);
    let cached = check(root, &[args, &["--cache"]].concat());
    let stderr = String::from_utf8(cached.stderr).unwrap();
    assert!(stderr.contains(stats), "{stderr}");
    assert_eq!(fresh.status.code(), cached.status.code(), "{stderr}");
    let output = String::from_utf8(cached.stdout).unwrap();
    assert_eq!(String::from_utf8(fresh.stdout).unwrap(), output);
    output
}

#[test]
fn local_results_follow_bytes_selectors_config_and_baselines() {
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path();
    let config = root.join("aplint.toml");
    let custom = "select=['AL212','Terms']\n[[regex]]\nname='Terms'\npattern='TODO'\nmessage='Check'\nfiles=['*.txt']";
    fs::write(&config, custom).unwrap();
    fs::write(root.join("Example.cls"), "@istest class Example {}").unwrap();
    let text = root.join("note.txt");
    fs::write(&text, "TODO").unwrap();
    let original = compare(root, &[], "hits=0, partial=0, misses=2");
    assert!(original.contains("Terms"));
    compare(root, &[], "hits=2, partial=0, misses=0");
    fs::write(&text, "DONE").unwrap();
    assert!(!compare(root, &[], "hits=1, partial=0, misses=1").contains("Terms"));
    fs::write(
        &config,
        format!("{custom}\n[rules.AL212]\nseverity='error'"),
    )
    .unwrap();
    assert!(compare(root, &[], "misses=2").contains("error"));
    compare(root, &["--select", "AL212"], "misses=1");
    let baseline = ["--baseline", "known.json"];
    assert!(
        check(root, &["--generate-baseline", "known.json", "--cache"])
            .status
            .success()
    );
    compare(root, &[], "misses=2");
    assert_eq!(compare(root, &baseline, "hits=2").trim(), "[]");
    assert!(compare(root, &[], "hits=2").contains("AL212"));
}

#[test]
fn apex_dependencies_outside_manifest_refresh_semantic_findings_only() {
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path();
    fs::create_dir(root.join("app")).unwrap();
    fs::create_dir(root.join("lib")).unwrap();
    let project = root.join("sfdx-project.json");
    fs::write(
        &project,
        r#"{"packageDirectories":[{"path":"app"},{"path":"lib"}]}"#,
    )
    .unwrap();
    fs::write(
        root.join("package.xml"),
        "<Package><types><members>Service</members><name>ApexClass</name></types></Package>",
    )
    .unwrap();
    fs::write(root.join("app/Service.cls"),"class Service { public static void run() {} public static void stale() {} public static void external(aa.Widget x){} }  \n").unwrap();
    let caller = root.join("lib/Caller.cls");
    fs::write(&caller, "class Caller { void go(){Service.run();} }").unwrap();
    let args = ["--select", "AL310,AL901", "--manifest", "package.xml"];
    compare(root, &args, "misses=1");
    let first = compare(root, &args, "hits=1");
    assert!(first.contains("stale") && first.contains("AL901"));
    fs::write(&caller, "class Caller { void go(){Service.stale();} }").unwrap();
    let changed = compare(root, &args, "partial=1");
    assert!(changed.contains("'run'") && changed.contains("AL901"));
    fs::write(&project, r#"{"packageDirectories":[{"path":"app"},{"path":"lib"}],"plugins":{"dependencies":[{"namespace":"aa"}]}}"#).unwrap();
    assert!(!compare(root, &args, "partial=1").contains("'external'"));
    fs::remove_file(caller).unwrap();
    compare(root, &args, "partial=1");
}

#[test]
fn flow_changes_invalidate_callers_in_the_same_folder() {
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path();
    let caller = include_str!("fixtures/rules/AL701.flow-meta.xml");
    let callee = include_str!("fixtures/rules/AL701_callee.flow-meta.xml");
    fs::write(root.join("AL701.flow-meta.xml"), caller).unwrap();
    fs::create_dir(root.join("other")).unwrap();
    fs::write(root.join("other/AL701.flow-meta.xml"), caller).unwrap();
    let target = root.join("AL701_callee.flow-meta.xml");
    let args = ["--select", "AL701"];
    compare(root, &args, "misses=2");
    fs::write(&target, callee).unwrap();
    assert!(compare(root, &args, "hits=1, partial=0, misses=2").contains("AL701"));
    compare(root, &args, "hits=3");
    fs::write(&target, "<Flow/>").unwrap();
    assert_eq!(
        compare(root, &args, "hits=1, partial=0, misses=2").trim(),
        "[]"
    );
    fs::remove_file(target).unwrap();
    compare(root, &args, "hits=1, partial=0, misses=1");
}

#[test]
fn cache_is_optional_and_damage_cannot_hide_findings() {
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path();
    let file = root.join("Example.cls");
    let dir = root.join(".aplint_cache");
    fs::write(&file, "@istest class Example {}").unwrap();
    assert_eq!(check(root, &[]).status.code(), Some(1));
    assert!(!dir.exists());
    compare(root, &[], "misses=1");
    assert_eq!(fs::read_to_string(dir.join(".gitignore")).unwrap(), "*\n");
    let cache = dir.join("check-v1.cache");
    let data = fs::read_to_string(&cache).unwrap();
    assert!(!data.contains("@istest class Example"));
    fs::write(&cache, data.replace("AL212", "AL213")).unwrap();
    compare(root, &[], "misses=1");
    fs::write(&cache, "truncated").unwrap();
    compare(root, &[], "misses=1");
    assert!(
        check(root, &["--cache", "--fix", "--select", "AL212"])
            .status
            .success()
    );
    assert_eq!(
        fs::read_to_string(file).unwrap(),
        "@IsTest class Example {}"
    );
    compare(root, &[], "misses=1");
}

#[test]
fn binary_assets_do_not_disable_text_caching() {
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path();
    fs::write(
        root.join("aplint.toml"),
        "select=['Terms']\n[[regex]]\nname='Terms'\npattern='TODO'\nmessage='Check'\nfiles=['*.txt']",
    )
    .unwrap();
    fs::write(root.join("bad.txt"), [255, 253]).unwrap();
    fs::write(root.join("null.txt"), b"TODO\0").unwrap();
    fs::write(root.join("real.txt"), "TODO").unwrap();
    compare(root, &[], "misses=3");
    let result = compare(root, &[], "hits=3, partial=0, misses=0");
    assert!(result.contains("real.txt"));
    assert!(!result.contains("null.txt"));
}

#[test]
fn changed_implementation_updates_interface_map_keys() {
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path();
    fs::write(root.join("Key.cls"), "interface Key {}").unwrap();
    fs::write(
        root.join("UseIt.cls"),
        "class UseIt { Map<Key,String> keys; }",
    )
    .unwrap();
    let implementation = root.join("Base.cls");
    let args = ["--select", "AL417"];
    compare(root, &args, "misses=2");
    fs::write(
        &implementation,
        "abstract class Base implements Key { public Integer hashCode(){return 1;} }",
    )
    .unwrap();
    assert!(compare(root, &args, "partial=2, misses=1").contains("AL417"));
    fs::remove_file(implementation).unwrap();
    assert_eq!(compare(root, &args, "partial=2, misses=0").trim(), "[]");
}

#[test]
fn unavailable_cache_and_unreadable_sources_preserve_results() {
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path();
    fs::write(root.join(".aplint_cache"), "existing file").unwrap();
    fs::write(root.join("Example.cls"), "@istest class Example {}").unwrap();
    let out = check(root, &["--cache"]);
    assert_eq!(out.status.code(), Some(1));
    assert!(
        String::from_utf8(out.stderr)
            .unwrap()
            .contains("could not write")
    );
    assert_eq!(
        fs::read_to_string(root.join(".aplint_cache")).unwrap(),
        "existing file"
    );
    fs::write(root.join("Invalid.cls"), [255]).unwrap();
    let out = check(root, &["--cache"]);
    let stderr = String::from_utf8(out.stderr).unwrap();
    assert!(stderr.contains("cache bypassed"), "{stderr}");
    assert!(stderr.contains("misses=2"), "{stderr}");
    assert_eq!(out.stdout, check(root, &[]).stdout);
}

#[test]
fn xpath_cache_tracks_expression_and_rendered_message() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    fs::write(
        root.join("Example.cls"),
        "class Example { void f(){ System.debug(1); } }",
    )
    .unwrap();
    let config = root.join("aplint.toml");
    let policy = r#"select=['xpath']
[[xpath]]
name='Policy'
expression="//MethodCallExpression[@MethodName=$method]"
pmd_message=true
message='Review {0} for ${team}'
properties={method='debug',team='Support'}
"#;
    fs::write(&config, policy).unwrap();
    let first = compare(root, &[], "misses=1");
    assert!(first.contains("Review debug for Support"));
    assert_eq!(compare(root, &[], "hits=1"), first);
    fs::write(&config, policy.replace("Support", "Sales")).unwrap();
    assert!(compare(root, &[], "misses=1").contains("Review debug for Sales"));
    fs::write(&config, policy.replace("MethodName", "FullMethodName")).unwrap();
    assert_eq!(compare(root, &[], "misses=1").trim(), "[]");
}

#[test]
fn cached_permission_files_follow_class_changes_outside_manifest() {
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path();
    fs::write(
        root.join("sfdx-project.json"),
        r#"{"packageDirectories":[{"path":"."}]}"#,
    )
    .unwrap();
    fs::write(
        root.join("aplint.toml"),
        "select=['MD001']\n[metadata]\ncomplete-apex-classes=true",
    )
    .unwrap();
    fs::write(
        root.join("Admin.profile-meta.xml"),
        "<Profile><classAccesses><apexClass>Service</apexClass></classAccesses></Profile>",
    )
    .unwrap();
    fs::write(
        root.join("package.xml"),
        "<Package><types><members>Admin</members><name>Profile</name></types></Package>",
    )
    .unwrap();
    let args = ["--manifest", "package.xml"];
    assert!(compare(root, &args, "misses=1").contains("MD001"));
    let class = root.join("Service.cls");
    fs::write(&class, "class Service {}").unwrap();
    assert!(!compare(root, &args, "misses=1").contains("MD001"));
    fs::remove_file(class).unwrap();
    assert!(compare(root, &args, "misses=1").contains("MD001"));
}

#[test]
fn cached_permissions_follow_schema_changes_outside_the_manifest() {
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path();
    fs::write(
        root.join("sfdx-project.json"),
        r#"{"packageDirectories":[{"path":"."}]}"#,
    )
    .unwrap();
    fs::write(root.join("aplint.toml"),"select=['metadata']\n[metadata]\ncomplete-custom-objects=true\ncomplete-custom-fields=true").unwrap();
    fs::write(
        root.join("Seller.permissionset-meta.xml"),
        r#"<PermissionSet>
<objectPermissions><object>Item__c</object></objectPermissions>
<fieldPermissions><field>Item__c.Color__c</field></fieldPermissions>
</PermissionSet>"#,
    )
    .unwrap();
    fs::write(
        root.join("package.xml"),
        "<Package><types><members>Seller</members><name>PermissionSet</name></types></Package>",
    )
    .unwrap();
    let args = ["--manifest", "package.xml"];
    let check_schema = || compare(root, &args, "misses=1");
    let missing = check_schema();
    assert!(missing.contains("MD002"));
    assert!(!missing.contains("MD003"));
    let dir = root.join("objects/Item__c");
    fs::create_dir_all(dir.join("fields")).unwrap();
    fs::write(dir.join("Item__c.object-meta.xml"), "<CustomObject/>").unwrap();
    assert!(check_schema().contains("MD003"));
    let field = dir.join("fields/Color__c.field-meta.xml");
    fs::write(&field, "<CustomField/>").unwrap();
    assert_eq!(check_schema().trim(), "[]");
    fs::remove_file(field).unwrap();
    assert!(check_schema().contains("MD003"));
}

#[test]
fn cached_flow_calls_refresh_outside_the_manifest() {
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path();
    fs::write(
        root.join("sfdx-project.json"),
        r#"{"packageDirectories":[{"path":"."}]}"#,
    )
    .unwrap();
    fs::write(
        root.join("aplint.toml"),
        "select=['MD004','MD005']\n[metadata]\ncomplete-apex-classes=true\ncomplete-flows=true",
    )
    .unwrap();
    fs::write(
        root.join("Caller.flow-meta.xml"),
        r#"<Flow>
<actionCalls><actionType>apex</actionType><actionName>Save</actionName></actionCalls>
<subflows><flowName>Child</flowName></subflows>
</Flow>"#,
    )
    .unwrap();
    fs::write(
        root.join("package.xml"),
        "<Package><types><members>Caller</members><name>Flow</name></types></Package>",
    )
    .unwrap();
    let check_refs = || compare(root, &["--manifest", "package.xml"], "misses=1");
    let before = check_refs();
    assert!(before.contains("MD004") && before.contains("MD005"));
    fs::write(root.join("Save.cls"), "class Save {}").unwrap();
    let child = root.join("Child.flow-meta.xml");
    fs::write(&child, "<Flow/>").unwrap();
    assert_eq!(check_refs().trim(), "[]");
    fs::remove_file(child).unwrap();
    assert!(check_refs().contains("MD005"));
}

#[test]
fn metadata_checks_reuse_unrelated_cached_file_types() {
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path();
    fs::write(
        root.join("sfdx-project.json"),
        r#"{"packageDirectories":[{"path":"."}]}"#,
    )
    .unwrap();
    fs::write(
        root.join("aplint.toml"),
        "[metadata]\ncomplete-apex-classes=true\ncomplete-flows=true",
    )
    .unwrap();
    fs::write(root.join("Run.flow-meta.xml"), "<Flow/>").unwrap();
    fs::write(root.join("Admin.profile-meta.xml"), "<Profile/>").unwrap();
    let permission_only = ["--select", "MD001"];
    compare(root, &permission_only, "misses=2");
    compare(root, &permission_only, "hits=2, partial=0, misses=0");
    compare(root, &["--select", "MD005"], "misses=1");
}

#[test]
fn cached_lwc_imports_follow_apex_method_edits_outside_manifest() {
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path();
    fs::write(
        root.join("sfdx-project.json"),
        r#"{"packageDirectories":[{"path":"."}]}"#,
    )
    .unwrap();
    fs::write(
        root.join("aplint.toml"),
        "select=['MD006','MD007','MD008']\n[metadata]\ncomplete-apex-classes=true",
    )
    .unwrap();
    fs::create_dir_all(root.join("lwc/card")).unwrap();
    fs::write(
        root.join("lwc/card/card.js"),
        "import alias from '@salesforce/apex/Service.load';",
    )
    .unwrap();
    fs::write(root.join("package.xml"),"<Package><types><members>card</members><name>LightningComponentBundle</name></types></Package>").unwrap();
    let check_refs = || compare(root, &["--manifest", "package.xml"], "misses=1");
    assert!(check_refs().contains("MD006"));
    let target = root.join("Service.cls");
    fs::write(&target, "public class Service {}").unwrap();
    assert!(check_refs().contains("MD007"));
    fs::write(
        &target,
        "public class Service {public static void load() {}}",
    )
    .unwrap();
    assert!(check_refs().contains("MD008"));
    fs::write(
        &target,
        "public class Service {@AuraEnabled public static void load() {}}",
    )
    .unwrap();
    assert_eq!(check_refs().trim(), "[]");
}

#[test]
fn cached_lwc_schema_imports_track_definitions_outside_the_manifest() {
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path();
    fs::write(
        root.join("sfdx-project.json"),
        r#"{"packageDirectories":[{"path":"."}]}"#,
    )
    .unwrap();
    fs::write(root.join("aplint.toml"),"select=['MD009','MD010']\n[metadata]\ncomplete-custom-objects=true\ncomplete-custom-fields=true").unwrap();
    fs::create_dir_all(root.join("lwc/card")).unwrap();
    fs::write(
        root.join("lwc/card/card.js"),
        "import field from '@salesforce/schema/Item__c.Color__c';",
    )
    .unwrap();
    fs::write(root.join("package.xml"),"<Package><types><members>card</members><name>LightningComponentBundle</name></types></Package>").unwrap();
    let check_refs = || compare(root, &["--manifest", "package.xml"], "misses=1");
    assert!(check_refs().contains("MD009"));
    let dir = root.join("objects/Item__c");
    fs::create_dir_all(dir.join("fields")).unwrap();
    fs::write(dir.join("Item__c.object-meta.xml"), "<CustomObject/>").unwrap();
    assert!(check_refs().contains("MD010"));
    let field = dir.join("fields/Color__c.field-meta.xml");
    fs::write(&field, "<CustomField/>").unwrap();
    assert_eq!(check_refs().trim(), "[]");
    fs::remove_file(field).unwrap();
    assert!(check_refs().contains("MD010"));
}

#[test]
fn metadata_cache_retains_dependencies_across_partial_refreshes() {
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path();
    fs::write(
        root.join("aplint.toml"),
        "select=['MD007']\n[metadata]\ncomplete-apex-classes=true",
    )
    .unwrap();
    for name in ["First", "Second"] {
        let dir = root.join("lwc").join(name);
        fs::create_dir_all(&dir).unwrap();
        fs::write(
            dir.join(format!("{name}.js")),
            format!("import action from '@salesforce/apex/{name}.load';"),
        )
        .unwrap();
        fs::write(
            root.join(format!("{name}.cls")),
            format!("public class {name} {{}}"),
        )
        .unwrap();
    }
    fs::write(root.join("package.xml"),"<Package><types><members>*</members><name>LightningComponentBundle</name></types></Package>").unwrap();
    let scan = |stats| compare(root, &["--manifest", "package.xml"], stats);
    scan("misses=2");
    let project = root.join("sfdx-project.json");
    fs::write(&project, r#"{"packageDirectories":[{"path":"."}]}"#).unwrap();
    assert_eq!(scan("misses=2").matches("MD007").count(), 2);
    fs::write(root.join("Other.cls"), "class Other {}").unwrap();
    scan("hits=2");
    for name in ["First", "Second"] {
        fs::write(
            root.join(format!("{name}.cls")),
            format!("public class {name} {{public static void load() {{}}}}"),
        )
        .unwrap();
        assert!(!scan("hits=1, partial=0, misses=1").contains(&format!("{name}.load")));
    }
    scan("hits=2");
    fs::remove_file(project).unwrap();
    scan("misses=2");
}

#[test]
fn relationship_cache_follows_retargeted_lookup_xml() {
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path();
    fs::write(
        root.join("aplint.toml"),
        "select=['MD010']\n[metadata]\ncomplete-custom-fields=true",
    )
    .unwrap();
    fs::write(
        root.join("sfdx-project.json"),
        r#"{"packageDirectories":[{"path":"."}]}"#,
    )
    .unwrap();
    fs::create_dir_all(root.join("lwc/card")).unwrap();
    fs::write(
        root.join("lwc/card/card.js"),
        "import region from '@salesforce/schema/Contact.Parent__r.Region__c';",
    )
    .unwrap();
    for object in ["Account", "Contact"] {
        fs::create_dir_all(root.join(format!("objects/{object}/fields"))).unwrap();
    }
    fs::write(
        root.join("objects/Account/fields/Region__c.field-meta.xml"),
        "",
    )
    .unwrap();
    let target = root.join("objects/Contact/fields/Parent__c.field-meta.xml");
    let change = |name| {
        fs::write(
            &target,
            format!("<CustomField><referenceTo>{name}</referenceTo></CustomField>"),
        )
        .unwrap()
    };
    change("Account");
    assert_eq!(compare(root, &[], "misses=1").trim(), "[]");
    compare(root, &[], "hits=1");
    change("Contact");
    assert!(compare(root, &[], "misses=1").contains("Contact.Region__c"));
}

#[test]
fn package_visibility_cache_replays_dependency_edges() {
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path();
    fs::write(
        root.join("aplint.toml"),
        "select=['MD001']\n[metadata]\ncomplete-apex-classes=true\ncheck-package-dependencies=true",
    )
    .unwrap();
    for dir in ["ui", "core", "other"] {
        fs::create_dir(root.join(dir)).unwrap();
    }
    fs::write(
        root.join("ui/A.profile-meta.xml"),
        "<Profile><classAccesses><apexClass>Service</apexClass></classAccesses></Profile>",
    )
    .unwrap();
    fs::write(root.join("core/Service.cls"), "class Service {}").unwrap();
    let change = |dep: &str| {
        fs::write(root.join("sfdx-project.json"),format!(r#"{{"packageDirectories":[{{"package":"UI","path":"ui","dependencies":[{{"package":"{dep}"}}]}},{{"package":"Core","path":"core"}},{{"package":"Other","path":"other"}}],"packageAliases":{{"Core":"0HoCore","Other":"0HoOther","Other@1":"04tOther"}}}}"#)).unwrap()
    };
    change("Core");
    assert_eq!(compare(root, &[], "misses=2").trim(), "[]");
    change("0HoCore");
    assert_eq!(compare(root, &[], "hits=2").trim(), "[]");
    change("0HoOther");
    assert!(compare(root, &[], "misses=1").contains("package 'Core'"));
    change("04tOther");
    assert!(compare(root, &[], "hits=2").contains("package 'Core'"));
    change("Core");
    assert_eq!(compare(root, &[], "misses=1").trim(), "[]");
}

#[test]
fn graph_follows_helpers_and_subtypes_outside_manifest() {
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path();
    fs::create_dir(root.join("app")).unwrap();
    fs::create_dir(root.join("lib")).unwrap();
    let project = root.join("sfdx-project.json");
    fs::write(
        &project,
        r#"{"packageDirectories":[{"path":"app"},{"path":"lib"}]}"#,
    )
    .unwrap();
    fs::write(
        root.join("package.xml"),
        "<Package><types><members>Service</members><name>ApexClass</name></types></Package>",
    )
    .unwrap();
    fs::write(
        root.join("app/Service.cls"),
        "public abstract class Service { void run(){while(true){Helper.save();}} }",
    )
    .unwrap();
    let helper = root.join("lib/Helper.cls");
    fs::write(&helper, "class Helper { static void save(){} }").unwrap();
    let args = ["--select", "graph", "--manifest", "package.xml"];
    let cold = compare(root, &args, "misses=1");
    assert!(cold.contains("GE001") && !cold.contains("GE002"));
    assert_eq!(cold, compare(root, &args, "hits=1"));
    fs::write(&helper,"class Helper extends SERVICE { static void save(){inner();} static void inner(){insert new Account();Schema.getGlobalDescribe();} }").unwrap();
    let changed = compare(root, &args, "partial=1");
    assert!(
        !changed.contains("GE001") && changed.contains("GE002") && changed.contains("GE003"),
        "{changed}"
    );
    assert!(changed.contains("service.run:1 -> helper.save:1 -> helper.inner:1 -> DML"));
    fs::remove_file(helper).unwrap();
    assert_eq!(cold, compare(root, &args, "partial=1"));
}

#[test]
fn graph_requires_explicit_selection_and_complete_package_paths() {
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path();
    fs::write(root.join("Service.cls"), "interface Service {}").unwrap();
    let default = check(root, &[]);
    assert!(!String::from_utf8(default.stdout).unwrap().contains("GE001"));
    assert!(
        !String::from_utf8(default.stderr)
            .unwrap()
            .contains("Graph preview")
    );
    let all = check(root, &["--select", "ALL"]);
    assert!(String::from_utf8(all.stdout).unwrap().contains("GE001"));
    assert!(
        String::from_utf8(all.stderr)
            .unwrap()
            .contains("Graph preview")
    );
    fs::write(
        root.join("sfdx-project.json"),
        r#"{"packageDirectories":[{"path":"."},{"path":"missing"}]}"#,
    )
    .unwrap();
    for args in [
        &["--select", "GE001"][..],
        &["--select", "graph", "--cache"],
    ] {
        let result = check(root, args);
        assert!(
            String::from_utf8(result.stderr)
                .unwrap()
                .contains("requires all package directories")
        );
    }
    let local = check(root, &["--select", "GE002"]);
    assert!(local.status.success());
}
