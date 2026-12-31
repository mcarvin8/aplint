use aplint::{
    config::Config,
    metadata::{
        Index,
        Kind::{self, *},
        Resolution::{self, *},
    },
};
use std::{
    fs,
    path::{Path, PathBuf},
};

fn write(root: &Path, path: &str, text: &str) -> PathBuf {
    let path = root.join(path);
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(&path, text).unwrap();
    path
}

fn project(root: &Path, paths: &[&str]) {
    let paths: Vec<_> = paths
        .iter()
        .map(|p| serde_json::json!({"path":p}))
        .collect();
    write(
        root,
        "sfdx-project.json",
        &serde_json::json!({
            "namespace":"Shop","plugins":{"dependencies":[{"namespace":" Pay "},{"namespace":"bad-ns"}]},
            "packageDirectories":paths
        })
        .to_string(),
    );
}

fn index(path: &Path, kinds: &[Kind]) -> Index {
    Index::discover(path, &Config::new(path), kinds)
        .unwrap()
        .unwrap()
}

fn resolved(index: &Index, kind: Kind, name: &str, path: &Path) {
    let Resolution::Resolved(def) = index.resolve(kind, name) else {
        panic!("{name}")
    };
    assert_eq!(def.path, path);
}

#[test]
fn metadata_only_input_finds_cross_package_targets() {
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path();
    project(root, &["ui", "core", "core/nested"]);
    let input = write(root, "ui/permissionsets/Team.permissionset-meta.xml", "");
    let class = write(root, "core/nested/classes/OrderService.cls", "");
    let object = write(root, "core/objects/Order__c/Order__c.object-meta.xml", "");
    let field = write(
        root,
        "core/objects/Account/fields/Sales_Region__c.field-meta.xml",
        "",
    );
    let flow = write(root, "core/flows/OrderService.flow-meta.xml", "");
    write(root, "core/classes/NotAClass.cls-meta.xml", "");
    write(root, "core/other/Bad__c.field-meta.xml", "");
    let ix = index(&input, &[ApexClass, Flow, Field, Object]);
    resolved(&ix, ApexClass, "SHOP.orderservice", &class);
    let Resolved(def) = ix.resolve(ApexClass, "OrderService") else {
        panic!()
    };
    assert_eq!(def.name, "OrderService");
    assert_eq!(def.package, root.join("core/nested"));
    resolved(&ix, Object, "shop__order__C", &object);
    resolved(&ix, Field, "account.SHOP__sales_region__C", &field);
    resolved(&ix, Flow, "Shop__OrderService", &flow);
    for (kind, name) in [
        (ApexClass, "NotAClass"),
        (Object, "Deleted__c"),
        (Field, "Account.Lost__c"),
        (Flow, "Deleted"),
    ] {
        assert_eq!(ix.resolve(kind, name), Missing, "{name}");
    }
    for (kind, name) in [
        (Object, "Account"),
        (Field, "Order__c.Name"),
        (Field, "Name"),
        (Field, "Order__c.X__r.Name"),
        (ApexClass, "other.OrderService"),
        (ApexClass, ".OrderService"),
        (ApexClass, "bad-ns.OrderService"),
        (ApexClass, "1invalid"),
        (ApexClass, "Bad-name"),
        (Object, "other__Order__c"),
    ] {
        assert_eq!(ix.resolve(kind, name), Unknown, "{name}");
    }
    assert_eq!(ix.resolve(ApexClass, "pay.OrderService"), External);
    assert_eq!(ix.resolve(Field, "Account.pay__Sales_Region__c"), External);
    assert_eq!(ix.resolve(Flow, "PAY__OrderService"), External);
}

#[test]
fn ambiguity_and_partial_sources_do_not_prove_absence() {
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path();
    assert!(
        Index::discover(root, &Config::new(root), &[])
            .unwrap()
            .is_none()
    );
    project(root, &["absent"]);
    assert!(
        Index::discover(root, &Config::new(root), &[])
            .unwrap()
            .is_none()
    );
    write(root, "one/First.cls", "");
    write(root, "one/Account.object", "");
    write(root, "two/first.cls", "");
    for bad in ["absent", "../", ""] {
        project(root, &["one", "two", bad]);
        let ix = index(root, &[ApexClass]);
        assert_eq!(ix.resolve(ApexClass, "MissingClass"), Unknown);
    }
    project(root, &["one", "two"]);
    let ix = index(root, &[ApexClass]);
    assert_eq!(ix.resolve(ApexClass, "First"), Unknown);
    assert_eq!(ix.resolve(ApexClass, "MissingClass"), Missing);
    assert_eq!(ix.resolve(Flow, "MissingFlow"), Unknown);
    resolved(&ix, Object, "Account", &root.join("one/Account.object"));
    assert_eq!(index(root, &[]).resolve(ApexClass, "MissingClass"), Unknown);
}

#[test]
fn nested_projects_are_isolated() {
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path();
    project(root, &["."]);
    project(&root.join("nested"), &["src"]);
    let inner = write(root, "nested/src/Inner.cls", "");
    let outer = write(root, "Outer.cls", "");
    let ix = index(root, &[]);
    resolved(&ix, ApexClass, "Outer", &outer);
    assert_eq!(ix.resolve(ApexClass, "Inner"), Unknown);
    let ix = index(&inner, &[]);
    resolved(&ix, ApexClass, "Inner", &inner);
    assert_eq!(ix.resolve(ApexClass, "Outer"), Unknown);
}

#[test]
fn filtered_files_only_weaken_their_own_kind() {
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path();
    project(root, &["src"]);
    write(root, "src/private/Secret.cls", "");
    write(root, "src/.ignore", "Ignored.flow-meta.xml\n");
    write(root, "src/Ignored.flow-meta.xml", "");
    let config = Config::load(&write(root, "aplint.toml", r#"exclude = ["src/private"]"#)).unwrap();
    let ix = Index::discover(root, &config, &[ApexClass, Flow, Field])
        .unwrap()
        .unwrap();
    assert_eq!(ix.resolve(ApexClass, "Secret"), Unknown);
    assert_eq!(ix.resolve(Flow, "Ignored"), Unknown);
    assert_eq!(ix.resolve(Field, "Contact.Flag__c"), Missing);
}

#[cfg(unix)]
#[test]
fn symlinks_cannot_supply_targets_or_prove_absence() {
    use std::os::unix::fs::symlink;
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path();
    project(root, &["local", "linked/src"]);
    write(root, "local/Here.cls", "");
    write(root, "outside/src/There.cls", "");
    symlink(root.join("outside"), root.join("linked")).unwrap();
    let ix = index(root, &[ApexClass]);
    assert_eq!(ix.resolve(ApexClass, "There"), Unknown);
    project(root, &["local"]);
    symlink(root.join("outside"), root.join("local/link")).unwrap();
    let ix = index(root, &[ApexClass]);
    assert_eq!(ix.resolve(ApexClass, "There"), Unknown);
}

#[test]
fn a_project_without_a_namespace_does_not_assume_foreign_ownership() {
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path();
    write(
        root,
        "sfdx-project.json",
        r#"{"packageDirectories":[{"path":"src"}]}"#,
    );
    let file = write(root, "src/Here.cls", "");
    write(root, "src/.git/Unrelated.cls", "");
    let ix = index(root, &[ApexClass]);
    resolved(&ix, ApexClass, "Here", &file);
    assert_eq!(ix.resolve(ApexClass, "shop.Here"), Unknown);
    assert_eq!(ix.resolve(ApexClass, "Unrelated"), Missing);
}

const ENABLED: &str = "[metadata]\ncomplete-apex-classes=true";
const PROFILE: &str = r#"<Profile>
  <classAccesses><apexClass>Missing</apexClass></classAccesses>
</Profile>"#;

fn workspace(root: &Path, settings: &str) -> aplint::Workspace {
    aplint::Workspace::new(Config::parse(settings, root).unwrap()).unwrap()
}

#[test]
fn missing_class_requires_an_explicit_complete_inventory_and_selected_rule() {
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path();
    let profile = write(root, "src/Admin.profile-meta.xml", PROFILE);
    let active = workspace(root, ENABLED);
    assert!(active.lint(&[&profile]).unwrap().diagnostics.is_empty());
    project(root, &["src"]);
    assert!(
        !workspace(root, "")
            .rules()
            .iter()
            .any(|r| r.meta().code == "MD001")
    );
    for settings in [
        "",
        "select=['ALL']",
        "select=['MD001']",
        "ignore=['metadata']\n[metadata]\ncomplete-apex-classes=true",
        "select=['metadata']\n[metadata]\ncomplete-apex-classes=false",
    ] {
        assert!(
            workspace(root, settings)
                .lint(&[&profile])
                .unwrap()
                .diagnostics
                .is_empty(),
            "{settings}"
        );
    }
    let metadata_only = workspace(root, "select=['MD001']");
    assert_eq!(metadata_only.lint(&[root]).unwrap().files_checked, 0);
    let report = active.lint(&[&profile]).unwrap();
    assert_eq!(report.diagnostics.len(), 1);
    let d = &report.diagnostics[0];
    assert_eq!(d.code, "MD001");
    assert_eq!(d.rule, "MissingApexClass");
    assert_eq!(d.category, "metadata");
    assert_eq!(d.severity.as_str(), "warning");
    assert!(d.message.contains("'Missing'"));
    let ignored = workspace(
        root,
        &format!("{ENABLED}\n[per-file-ignores]\n'*.profile-meta.xml'=['MD001']"),
    );
    assert!(ignored.lint(&[&profile]).unwrap().diagnostics.is_empty());
    let baseline = root.join("baseline.json");
    active.generate_baseline(&[&profile], &baseline).unwrap();
    assert!(
        active
            .lint_with_baseline(&[&profile], &baseline)
            .unwrap()
            .diagnostics
            .is_empty()
    );
    project(root, &["src", "missing"]);
    assert!(active.lint(&[&profile]).unwrap().diagnostics.is_empty());
}

#[test]
fn manifest_restricts_callers_and_keeps_other_packages_visible() {
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path();
    project(root, &["core", "ui"]);
    write(root, "core/classes/Present.cls", "class Present {}");
    write(root, "ui/Admin.profile-meta.xml", PROFILE);
    write(
        root,
        "ui/Other.permissionset-meta.xml",
        &PROFILE.replace("Profile", "PermissionSet"),
    );
    let file = write(
        root,
        "ui/Admin.permissionset-meta.xml",
        r#"<PermissionSet xmlns="http://soap.sforce.com/2006/04/metadata">
<classAccesses><apexClass>shop.PRESENT</apexClass></classAccesses>
<classAccesses><apexClass>pay.Other</apexClass></classAccesses>
<classAccesses><apexClass>unknown.Other</apexClass></classAccesses>
<classAccesses><apexClass>
    Gone
</apexClass><enabled>false</enabled></classAccesses>
</PermissionSet>"#,
    );
    let manifest = write(
        root,
        "package.xml",
        "<Package><types><members>admin</members><name>PermissionSet</name></types></Package>",
    );
    let settings =
        format!("select=['MissingApexClass']\n{ENABLED}\n[rules.MD001]\nseverity='error'");
    let ws = workspace(root, &settings)
        .with_manifests(&[&manifest])
        .unwrap();
    let report = ws.lint(&[root.join("ui")]).unwrap();
    assert_eq!(report.files_checked, 1);
    assert!(report.warnings.is_empty());
    assert_eq!(report.diagnostics.len(), 1);
    let d = &report.diagnostics[0];
    assert_eq!(Path::new(&d.path), file);
    assert_eq!((d.line, d.column), (6, 5));
    assert_eq!(d.severity.as_str(), "error");
    assert!(d.message.contains("Gone"));
    let profiles = write(
        root,
        "profiles.xml",
        "<Package><types><members>*</members><name>Profile</name></types></Package>",
    );
    let ws = workspace(root, &settings)
        .with_manifests(&[manifest, profiles])
        .unwrap();
    let report = ws.lint(&[root]).unwrap();
    assert_eq!(report.files_checked, 2);
    assert_eq!(report.diagnostics.len(), 2);
}

#[test]
fn only_direct_literal_class_access_values_in_salesforce_documents_count() {
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path();
    project(root, &["src"]);
    let ws = workspace(root, &format!("select=['metadata']\n{ENABLED}"));
    for name in [
        "Bad.profile-meta.xml",
        "Bad.permissionset-meta.xml",
        "Unrelated.xml",
    ] {
        write(
            root,
            &format!("src/{name}"),
            "<Profile><classAccesses><apexClass>Invalid</apexClass>",
        );
    }
    write(root, "src/Wrong.permissionset-meta.xml", PROFILE);
    write(
        root,
        "src/Foreign.profile-meta.xml",
        &PROFILE.replace("<Profile>", r#"<Profile xmlns="urn:other">"#),
    );
    write(root, "src/NotMetadata.xml", PROFILE);
    write(
        root,
        "src/Real.profile-meta.xml",
        r#"<Profile xmlns:f="urn:other">
<apexClass>WrongParent</apexClass>
<other><apexClass>Nested</apexClass></other>
<classAccesses>
  <other>WrongChild</other>
  <f:apexClass>Foreign</f:apexClass>
  <apexClass/>
  <apexClass>  </apexClass>
  <apexClass>Part<!-- comment -->Two</apexClass>
  <apexClass><other>Part</other></apexClass>
  <apexClass>One</apexClass>
  <apexClass><![CDATA[ Two ]]></apexClass>
</classAccesses>
</Profile>"#,
    );
    let report = ws.lint(&[root]).unwrap();
    assert_eq!(report.files_checked, 5);
    let ds = report.diagnostics;
    assert_eq!(ds.len(), 2, "{ds:?}");
    assert_eq!((ds[0].line, ds[0].column), (11, 14));
    assert_eq!((ds[1].line, ds[1].column), (12, 24));
}
