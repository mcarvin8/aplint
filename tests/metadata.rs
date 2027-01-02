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

const SCHEMA: &str = "[metadata]\ncomplete-custom-objects=true\ncomplete-custom-fields=true";

#[test]
fn schema_permissions_require_independent_inventory_assertions() {
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path();
    project(root, &["ui"]);
    let profile = write(
        root,
        "ui/Admin.profile-meta.xml",
        r#"<Profile>
<classAccesses><apexClass>Deleted</apexClass></classAccesses>
<objectPermissions><object>Lost__c</object></objectPermissions>
<fieldPermissions><field>Lost__c.Removed__c</field></fieldPermissions>
<fieldPermissions><field>
    Account.Retired__c
</field></fieldPermissions>
</Profile>"#,
    );
    for (settings, expected) in [
        ("select=['ALL']", vec![]),
        (
            "select=['metadata']\n[metadata]\ncomplete-custom-objects=true",
            vec!["MD002"],
        ),
        ("[metadata]\ncomplete-custom-fields=true", vec!["MD003"]),
        (SCHEMA, vec!["MD002", "MD003"]),
        (&format!("select=['MD002']\n{SCHEMA}"), vec!["MD002"]),
        (
            &format!("ignore=['MissingCustomObject']\n{SCHEMA}"),
            vec!["MD003"],
        ),
        (
            &format!("select=['MD']\n{SCHEMA}\ncomplete-apex-classes=true"),
            vec!["MD001", "MD002", "MD003"],
        ),
    ] {
        let report = workspace(root, settings).lint(&[&profile]).unwrap();
        assert_eq!(
            report
                .diagnostics
                .iter()
                .map(|d| d.code.as_ref())
                .collect::<Vec<_>>(),
            expected,
            "{settings}"
        );
    }
    let ws = workspace(
        root,
        &format!("{SCHEMA}\n[rules.MissingCustomField]\nseverity='error'"),
    );
    let ds = ws.lint(&[&profile]).unwrap().diagnostics;
    assert_eq!(ds[0].rule, "MissingCustomObject");
    assert!(ds[0].message.contains("Custom object 'Lost__c'"));
    assert_eq!(ds[1].rule, "MissingCustomField");
    assert_eq!((ds[1].line, ds[1].column), (6, 5));
    assert_eq!(ds[1].severity.as_str(), "error");
    assert!(ds[1].message.contains("Custom field 'Account.Retired__c'"));
}

#[test]
fn schema_permissions_resolve_decomposed_fields_across_packages_and_skip_uncertain_targets() {
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path();
    project(root, &["ui", "core"]);
    write(root, "core/objects/Item__c/Item__c.object-meta.xml", "");
    write(
        root,
        "core/objects/Item__c/fields/Color__c.field-meta.xml",
        "",
    );
    write(
        root,
        "core/objects/Account/fields/Area__c.field-meta.xml",
        "",
    );
    write(root, "core/objects/Old__c.object", "");
    write(root, "core/objects/AccountHistory.object", "");
    write(
        root,
        "core/objects/Policy__mdt/Policy__mdt.object-meta.xml",
        "",
    );
    write(root, "core/objects/Dup__c/Dup__c.object-meta.xml", "");
    write(root, "ui/objects/Dup__c/Dup__c.object-meta.xml", "");
    let mut xml =
        String::from(r#"<PermissionSet xmlns="http://soap.sforce.com/2006/04/metadata">"#);
    for object in [
        "Account",
        "shop__Item__c",
        "pay__Other__c",
        "other__Foreign__c",
        "Bad__mdt",
        "Dup__c",
        "Old__c",
        "Wrong.Path__c",
    ] {
        xml.push_str(&format!(
            "<objectPermissions><object>{object}</object></objectPermissions>"
        ));
    }
    for field in [
        "Account.Name",
        "Item__c.Name",
        "ACCOUNT.area__C",
        "shop__Item__c.SHOP__Color__c",
        "Item__c.pay__Code__c",
        "pay__Other__c.Field__c",
        "Account.other__Field__c",
        "Account.Parent.Name__c",
        "Account.Address__s",
        "Account.Contact__pc",
        "Item__c.Owner__r",
        "Item__r.Bad__c",
        "Policy__mdt.Key__c",
        "Old__c.Hidden__c",
        "AccountHistory.Key__c",
        "Dup__c.Name__c",
        "Invalid__c",
        "Account.Color__c",
        "Shop__Item__c.Shop__Gone__c",
    ] {
        xml.push_str(&format!(
            "\n<fieldPermissions><field>{field}</field></fieldPermissions>"
        ));
    }
    xml.push_str("</PermissionSet>");
    write(root, "ui/Seller.permissionset-meta.xml", &xml);
    let manifest = write(
        root,
        "package.xml",
        "<Package><types><members>Seller</members><name>PermissionSet</name></types></Package>",
    );
    let ws = workspace(root, &format!("select=['metadata']\n{SCHEMA}"))
        .with_manifests(&[manifest])
        .unwrap();
    let report = ws.lint(&[root.join("ui")]).unwrap();
    assert_eq!(report.files_checked, 1);
    let ds = report.diagnostics;
    assert_eq!(ds.len(), 2, "{ds:?}");
    assert!(ds[0].message.contains("Account.Color__c"));
    assert!(ds[1].message.contains("Shop__Item__c.Shop__Gone__c"));
}

#[test]
fn ignored_fields_weaken_only_field_coverage() {
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path();
    project(root, &["src"]);
    write(
        root,
        "src/objects/Account/fields/Private__c.field-meta.xml",
        "",
    );
    write(
        root,
        "src/User.profile-meta.xml",
        r#"<Profile>
<objectPermissions><object>Deleted__c</object></objectPermissions>
<fieldPermissions><field>Account.Retired__c</field></fieldPermissions>
</Profile>"#,
    );
    let ws = workspace(root, &format!("exclude=['*.field-meta.xml']\n{SCHEMA}"));
    let ds = ws.lint(&[root]).unwrap().diagnostics;
    assert_eq!(ds.len(), 1);
    assert_eq!(ds[0].code, "MD002");
}

const FLOW_REFS: &str = "[metadata]\ncomplete-apex-classes=true\ncomplete-flows=true";

#[test]
fn flow_references_use_independent_completeness_and_selection() {
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path();
    project(root, &["src"]);
    let file = write(
        root,
        "src/Run.flow-meta.xml",
        r#"<Flow xmlns="http://soap.sforce.com/2006/04/metadata">
<actionCalls><actionType> apex </actionType><actionName>
   DeletedAction
</actionName></actionCalls>
<subflows><flowName>Deleted_Flow</flowName></subflows>
</Flow>"#,
    );
    for (settings, expected) in [
        ("select=['ALL']", vec![]),
        (ENABLED, vec!["MD004"]),
        ("[metadata]\ncomplete-flows=true", vec!["MD005"]),
        (
            &format!("select=['metadata']\n{FLOW_REFS}"),
            vec!["MD004", "MD005"],
        ),
        (
            &format!("select=['MissingFlowApexAction']\n{FLOW_REFS}"),
            vec!["MD004"],
        ),
        (
            &format!("select=['MissingSubflow']\n{FLOW_REFS}"),
            vec!["MD005"],
        ),
        (&format!("select=['MD001','MD003']\n{FLOW_REFS}"), vec![]),
        (&format!("select=['flow']\n{FLOW_REFS}"), vec![]),
    ] {
        let report = workspace(root, settings).lint(&[&file]).unwrap();
        assert_eq!(
            report
                .diagnostics
                .iter()
                .map(|d| d.code.as_ref())
                .collect::<Vec<_>>(),
            expected,
            "{settings}"
        );
    }
    let ws = workspace(
        root,
        &format!("{FLOW_REFS}\n[rules.MD005]\nseverity='error'"),
    );
    let ds = ws.lint(&[&file]).unwrap().diagnostics;
    assert_eq!((ds[0].line, ds[0].column), (3, 4));
    assert!(ds[0].message.contains("Apex class 'DeletedAction'"));
    assert_eq!((ds[1].line, ds[1].column), (5, 21));
    assert!(ds[1].message.contains("Flow 'Deleted_Flow'"));
    assert_eq!(ds[1].severity.as_str(), "error");
    project(root, &["src", "absent"]);
    assert!(ws.lint(&[&file]).unwrap().diagnostics.is_empty());
}

#[test]
fn flow_manifest_keeps_external_package_targets_and_rejects_nonliteral_calls() {
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path();
    project(root, &["ui", "core"]);
    write(root, "core/classes/Save.cls", "class Save {}");
    write(root, "core/flows/Child.flow-meta.xml", "<Flow/>");
    write(root, "core/flows/Old.flow", "<Flow/>");
    write(root, "core/flows/Versioned-3.flow", "<Flow/>");
    write(
        root,
        "ui/Other.flow-meta.xml",
        "<Flow><subflows><flowName>Unselected</flowName></subflows></Flow>",
    );
    let manifest = write(
        root,
        "package.xml",
        "<Package><types><members>Run</members><name>Flow</name></types></Package>",
    );
    write(
        root,
        "ui/Run.flow",
        r#"<Flow xmlns:f="urn:foreign">
<actionCalls><actionName>shop.SAVE</actionName><actionType>apex</actionType></actionCalls>
<actionCalls><actionType>apex</actionType><actionName>pay.Action</actionName></actionCalls>
<actionCalls><actionType>apex</actionType><actionName>pkg__Action</actionName></actionCalls>
<actionCalls><actionType>apex</actionType><actionName>{!resource}</actionName></actionCalls>
<actionCalls><actionType>emailSimple</actionType><actionName>Send</actionName></actionCalls>
<actionCalls><actionType>apex</actionType><actionType>apex</actionType><actionName>Dup</actionName></actionCalls>
<actionCalls><f:actionType>apex</f:actionType><actionName>Foreign</actionName></actionCalls>
<actionCalls><actionName>NoType</actionName></actionCalls>
<actionCalls><actionType>apex<!-- split -->Other</actionType><actionName>Mixed</actionName></actionCalls>
<actionCalls><actionType>apex</actionType><actionName>Gone</actionName></actionCalls>
<subflows><flowName>shop__CHILD</flowName></subflows>
<subflows><flowName>Old</flowName></subflows>
<subflows><flowName>Versioned</flowName></subflows>
<subflows><flowName>pay__Flow</flowName></subflows>
<subflows><flowName>unknown__Flow</flowName></subflows>
<subflows><flowName>Run</flowName></subflows>
<subflows><flowName>{!child}</flowName></subflows>
<subflows><flowName>Missing</flowName></subflows>
<classAccesses><apexClass>WrongRoot</apexClass></classAccesses>
</Flow>"#,
    );
    let ws = workspace(root, FLOW_REFS)
        .with_manifests(&[manifest])
        .unwrap();
    let report = ws.lint(&[root.join("ui")]).unwrap();
    assert_eq!(report.files_checked, 1);
    assert!(report.warnings.is_empty());
    let ds = report.diagnostics;
    assert_eq!(ds.len(), 2, "{ds:?}");
    assert!(ds[0].message.contains("'Gone'"));
    assert!(ds[1].message.contains("'Missing'"));
}

#[test]
fn flow_cycle_checks_and_reference_checks_share_callers() {
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path();
    project(root, &["src"]);
    let caller = include_str!("fixtures/rules/AL701.flow-meta.xml").replace(
        "</Flow>",
        "<subflows><flowName>Gone</flowName></subflows></Flow>",
    );
    write(root, "src/AL701.flow-meta.xml", &caller);
    write(
        root,
        "src/AL701_callee.flow-meta.xml",
        include_str!("fixtures/rules/AL701_callee.flow-meta.xml"),
    );
    let ws = workspace(root, &format!("select=['AL701','MD005']\n{FLOW_REFS}"));
    let ds = ws.lint(&[root]).unwrap().diagnostics;
    assert!(ds.iter().any(|d| d.code == "AL701"));
    let missing = ds.iter().filter(|d| d.code == "MD005").collect::<Vec<_>>();
    assert_eq!(missing.len(), 1, "{missing:?}");
    assert!(missing[0].message.contains("'Gone'"));
}

const LWC_REFS: &str = "select=['MD006','MD007','MD008']\n[metadata]\ncomplete-apex-classes=true";

#[test]
fn lwc_manifest_resolves_methods_across_packages_and_respects_rule_selection() {
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path();
    project(root, &["core", "ui"]);
    write(
        root,
        "core/classes/Service.cls",
        r#"global class Service {
        @AuraEnabled(cacheable=true) public static String load() {return 'ok';}
        @AuraEnabled global static void resume() {}
        public static void hidden() {}
        @AuraEnabled public void instanceCall() {}
        @AuraEnabled private static void internalCall() {}
        public class Nested {public static void nestedOnly() {}}
    }"#,
    );
    let file = write(
        root,
        "ui/lwc/card/card.ts",
        r#"import alias from '@salesforce/apex/Shop.service.LOAD';
import more from '@salesforce/apexContinuation/Service.resume';
import missing from '@salesforce/apex/Deleted.load';
import nested from '@salesforce/apex/Service.nestedOnly';
import hidden from '@salesforce/apex/Service.hidden';
import instance from '@salesforce/apex/Service.instanceCall';
import internal from '@salesforce/apex/Service.internalCall';
const value: string = 'ok';"#,
    );
    write(
        root,
        "ui/lwc/other/other.js",
        "import run from '@salesforce/apex/Unknown.run';",
    );
    let manifest = write(
        root,
        "package.xml",
        "<Package><types><members>card</members><name>LightningComponentBundle</name></types></Package>",
    );
    let check = |settings: &str| {
        workspace(root, settings)
            .with_manifests(&[&manifest])
            .unwrap()
            .lint(&[root.join("ui")])
            .unwrap()
    };
    let report = check(&format!("{LWC_REFS}\n[rules.MD007]\nseverity='error'"));
    assert_eq!(report.files_checked, 1);
    assert!(report.warnings.is_empty());
    let ds = report.diagnostics;
    assert_eq!(
        ds.iter()
            .map(|d| (d.code.as_ref(), d.line))
            .collect::<Vec<_>>(),
        [
            ("MD006", 3),
            ("MD007", 4),
            ("MD008", 5),
            ("MD008", 6),
            ("MD008", 7)
        ]
    );
    assert_eq!(ds[0].column, 22);
    assert_eq!(Path::new(&ds[0].path), file);
    assert!(ds[0].message.contains("'Deleted'"));
    assert_eq!(ds[1].severity.as_str(), "error");
    assert!(ds[1].message.contains("'Service.nestedOnly'"));
    assert!(ds[2].message.contains("@AuraEnabled"));
    for (name, expected) in [
        ("MissingLwcApexClass", 1),
        ("MissingLwcApexMethod", 1),
        ("UnexposedLwcApexMethod", 3),
    ] {
        let report = check(&format!("select=['{name}']\n{ENABLED}"));
        assert_eq!(report.diagnostics.len(), expected);
        assert!(report.diagnostics.iter().all(|d| d.rule == name));
    }
    assert!(check("select=['metadata']").diagnostics.is_empty());
    assert!(
        check("select=['ALL']")
            .diagnostics
            .iter()
            .all(|d| d.category != "metadata")
    );
    let defaults = check(ENABLED);
    assert_eq!(
        defaults
            .diagnostics
            .iter()
            .filter(|d| d.category == "metadata")
            .count(),
        5
    );
}

#[test]
fn lwc_apex_skips_ambiguous_imports_and_unreliable_declarations() {
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path();
    project(root, &["src"]);
    for (name, source) in [
        ("Bad", "public class Bad { public void broken("),
        ("Mismatch", "public class Another {}"),
        ("Derived", "public class Derived extends Parent {}"),
        (
            "Duplicate",
            "public class Duplicate {} public class Another {}",
        ),
        (
            "Overloads",
            "public class Overloads {public static void run() {} public static void run(Integer i) {}}",
        ),
    ] {
        write(root, &format!("src/classes/{name}.cls"), source);
    }
    write(
        root,
        "src/lwc/card/card.ts",
        r#"import a from '@salesforce/apex/Bad.run';
import b from '@salesforce/apex/Mismatch.run';
import c from '@salesforce/apex/Derived.run';
import d from '@salesforce/apex/Duplicate.run';
import e from '@salesforce/apex/Overloads.run';
import f from '@salesforce/apex/pay.External.run';
import g from '@salesforce/apex/pkg__Class.run';
import h from '@salesforce/apex/other.Missing.run';
import i from '@salesforce/apex/Deleted.not-valid';
import type Foo from '@salesforce/apex/Ghost.run';
import { named } from '@salesforce/apex/Ghost.run';
import '@salesforce/apex/Ghost.run';
// import nope from '@salesforce/apex/Missing.run';
const text = "import nope from '@salesforce/apex/Missing.run';";
const module = import('@salesforce/apex/Ghost.run');
// aplint-disable-next-line MD006
import suppressed from '@salesforce/apex/Ghost.run';
"#,
    );
    for file in ["__tests__/card.test.js", "__mocks__/card.js", "types.d.ts"] {
        write(
            root,
            &format!("src/lwc/card/{file}"),
            "import nope from '@salesforce/apex/Deleted.run';",
        );
    }
    write(
        root,
        "src/lwc/card/broken.js",
        "import nope from '@salesforce/apex/Deleted.run'; const = ;",
    );
    let report = workspace(root, LWC_REFS)
        .lint(&[root.join("src/lwc")])
        .unwrap();
    assert_eq!(report.files_checked, 2);
    assert!(report.diagnostics.is_empty(), "{:?}", report.diagnostics);
}

#[test]
fn lwc_apex_imports_coexist_with_lightning_rules() {
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path();
    project(root, &["src"]);
    let file = write(
        root,
        "src/lwc/card/card.js",
        r#"import load from '@salesforce/apexContinuation/Deleted.load';
import { LightningElement } from 'lwc';
export default class Card extends LightningElement {
    connectedCallback() { setTimeout(() => {}, 1); }
}"#,
    );
    let ws = workspace(root, &format!("select=['lwc','metadata']\n{ENABLED}"));
    let ds = ws.lint(&[&file]).unwrap().diagnostics;
    assert!(ds.iter().any(|d| d.code == "MD006"));
    assert!(ds.iter().any(|d| d.category == "lwc"), "{ds:?}");
}

#[test]
fn lwc_schema_checks_are_independent_and_report_only_one_problem_per_import() {
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path();
    project(root, &["ui"]);
    let file = write(
        root,
        "ui/lwc/card/card.ts",
        r#"import missing from '@salesforce/schema/Deleted__c';
import parent from '@salesforce/schema/Other__c.Color__c';
import alias from '@salesforce/schema/Account.Color__c';
import run from '@salesforce/apex/Service.run';
const label: string = 'card';"#,
    );
    for (settings, expected) in [
        ("select=['ALL']", vec![]),
        ("select=['metadata']", vec![]),
        (
            "select=['MD009','MD010']\n[metadata]\ncomplete-apex-classes=true",
            vec![],
        ),
        (
            "select=['metadata']\n[metadata]\ncomplete-custom-objects=true",
            vec!["MD009", "MD009"],
        ),
        ("[metadata]\ncomplete-custom-fields=true", vec!["MD010"]),
        (
            &format!("select=['MissingLwcCustomObject']\n{SCHEMA}"),
            vec!["MD009", "MD009"],
        ),
        (
            &format!("select=['MissingLwcCustomField']\n{SCHEMA}"),
            vec!["MD010"],
        ),
        (&format!("select=['MD002','MD003']\n{SCHEMA}"), vec![]),
        (
            &format!("select=['metadata']\n{SCHEMA}\ncomplete-apex-classes=true"),
            vec!["MD009", "MD009", "MD010", "MD006"],
        ),
    ] {
        let ds = workspace(root, settings)
            .lint(&[&file])
            .unwrap()
            .diagnostics;
        assert_eq!(
            ds.iter()
                .filter(|d| d.category == "metadata")
                .map(|d| d.code.as_ref())
                .collect::<Vec<_>>(),
            expected,
            "{settings}"
        );
    }
    let ws = workspace(root, &format!("{SCHEMA}\n[rules.MD010]\nseverity='error'"));
    let ds = ws.lint(&[&file]).unwrap().diagnostics;
    assert_eq!(ds.len(), 3);
    assert_eq!(ds[0].rule, "MissingLwcCustomObject");
    assert!(ds[1].message.contains("Custom object 'Other__c'"));
    assert_eq!(ds[2].rule, "MissingLwcCustomField");
    assert!(ds[2].message.contains("Custom field 'Account.Color__c'"));
    assert_eq!((ds[2].line, ds[2].column), (3, 20));
    assert_eq!(ds[2].severity.as_str(), "error");
    project(root, &["ui", "omitted"]);
    assert!(ws.lint(&[&file]).unwrap().diagnostics.is_empty());
}

#[test]
fn lwc_schema_manifest_resolves_local_references_and_skips_unsupported_imports() {
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path();
    project(root, &["ui", "core"]);
    write(root, "core/objects/Item__c/Item__c.object-meta.xml", "");
    write(
        root,
        "core/objects/Item__c/fields/Color__c.field-meta.xml",
        "",
    );
    write(
        root,
        "core/objects/Account/fields/External_Id__c.field-meta.xml",
        "",
    );
    write(root, "core/objects/Legacy__c.object", "");
    write(
        root,
        "ui/lwc/other/other.js",
        "import missing from '@salesforce/schema/Other__c';",
    );
    write(
        root,
        "ui/lwc/card/card.ts",
        r#"import standard from '@salesforce/schema/Account';
import local from '@salesforce/schema/shop__ITEM__c';
import present from '@salesforce/schema/Item__c.Shop__COLOR__c';
import externalId from '@salesforce/schema/Account.External_Id__c';
import generated from '@salesforce/schema/Item__c.Name';
import person from '@salesforce/schema/Account.Test__pc';
import compound from '@salesforce/schema/Item__c.Location__Latitude__s';
import settings from '@salesforce/schema/Flag__mdt.Test__c';
import legacy from '@salesforce/schema/Legacy__c.Test__c';
import related from '@salesforce/schema/Item__c.Owner.Test__c';
import managed from '@salesforce/schema/pay__Item__c';
import unknown from '@salesforce/schema/pkg__Item__c.Field__c';
import extension from '@salesforce/schema/Item__c.pay__Value__c';
import type Shape from '@salesforce/schema/Missing__c';
import { named } from '@salesforce/schema/Missing__c';
const text = "import fake from '@salesforce/schema/Missing__c';";
const dynamic = import('@salesforce/schema/Missing__c');
// aplint-disable-next-line MD009
import ignored from '@salesforce/schema/Ignored__c';
import gone from '@salesforce/schema/Shop__Item__c.Removed__c';"#,
    );
    let manifest = write(
        root,
        "package.xml",
        "<Package><types><members>card</members><name>LightningComponentBundle</name></types></Package>",
    );
    let ws = workspace(root, &format!("select=['metadata']\n{SCHEMA}"))
        .with_manifests(&[manifest])
        .unwrap();
    let report = ws.lint(&[root.join("ui")]).unwrap();
    assert_eq!(report.files_checked, 1);
    assert!(report.warnings.is_empty());
    assert_eq!(report.diagnostics.len(), 1, "{:?}", report.diagnostics);
    assert_eq!(report.diagnostics[0].code, "MD010");
    assert!(
        report.diagnostics[0]
            .message
            .contains("Shop__Item__c.Removed__c")
    );
}

#[test]
fn inventory_settings_gate_metadata_even_with_explicit_selection() {
    let root = Path::new(".");
    for (settings, expected) in [
        ("", vec![]),
        (
            "complete-apex-classes=true",
            vec!["MD001", "MD004", "MD006", "MD007", "MD008"],
        ),
        ("complete-custom-objects=true", vec!["MD002", "MD009"]),
        ("complete-custom-fields=true", vec!["MD003", "MD010"]),
        ("complete-flows=true", vec!["MD005"]),
    ] {
        let config = Config::parse(&format!("[metadata]\n{settings}"), root).unwrap();
        for select in [
            vec![],
            vec!["ALL".into()],
            vec!["metadata".into()],
            vec!["MD".into()],
        ] {
            let active = config.selected_rules(&select, &[]).unwrap();
            let codes: Vec<_> = active
                .iter()
                .map(|r| r.meta().code)
                .filter(|c| c.starts_with("MD"))
                .collect();
            assert_eq!(codes, expected, "{settings}, {select:?}");
        }
    }
}

#[test]
fn inactive_metadata_notice_is_specific_to_an_entirely_disabled_selection() {
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path();
    write(root, "src/Test.cls", "class Test {}");
    for (settings, warn) in [
        ("select=['MD001']", true),
        ("select=['MD001']\n[metadata]\ncomplete-flows=true", true),
        ("select=['metadata']\nignore=['metadata']", false),
        ("select=['MD001','AL401']", false),
        ("select=['ALL']", false),
        (
            "select=['MD001','Note']\n[[regex]]\nname='Note'\npattern='TODO'\nmessage='Test'\nfiles=['*.cls']",
            false,
        ),
    ] {
        let report = workspace(root, settings).lint(&[root]).unwrap();
        if settings == "select=['ALL']" {
            assert_eq!(report.warnings.len(), 1);
            assert!(report.warnings[0].contains("Graph preview"));
        }
        let metadata_notices = report
            .warnings
            .iter()
            .filter(|w| w.contains("[metadata]"))
            .count();
        assert_eq!(metadata_notices, usize::from(warn), "{settings}");
        if warn {
            assert!(report.warnings[0].contains("[metadata]"));
        }
    }
}

#[test]
fn cli_catalog_lists_all_metadata_but_sarif_and_stats_only_include_active_rules() {
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path();
    project(root, &["src"]);
    write(root, "src/Admin.profile-meta.xml", PROFILE);
    write(root, "aplint.toml", SCHEMA);
    let run = |args: &[&str]| {
        let result = std::process::Command::new(env!("CARGO_BIN_EXE_aplint"))
            .current_dir(root)
            .args(args)
            .output()
            .unwrap();
        let stderr = String::from_utf8(result.stderr).unwrap();
        assert!(result.status.success(), "{args:?} {stderr}");
        (
            serde_json::from_slice::<serde_json::Value>(&result.stdout).unwrap(),
            stderr,
        )
    };
    let (catalog, _) = run(&[
        "rules",
        "--select",
        "metadata",
        "--format",
        "json",
        "--isolated",
    ]);
    let rows = catalog.as_array().unwrap();
    assert_eq!(rows.len(), 10);
    for (n, rule) in rows.iter().enumerate() {
        assert_eq!(rule["code"], format!("MD{:03}", n + 1));
        assert_eq!(rule["category"], "metadata");
        assert_eq!(rule["severity"], "warning");
        assert!(rule["pmd"].is_null());
    }
    let (fixable, _) = run(&[
        "rules",
        "--select",
        "metadata",
        "--fixable",
        "--format",
        "json",
    ]);
    assert_eq!(fixable, serde_json::json!([]));
    let (log, stats) = run(&[
        "check", "src", "--cache", "--select", "metadata", "--format", "sarif", "--stats",
    ]);
    let rules = log["runs"][0]["tool"]["driver"]["rules"]
        .as_array()
        .unwrap();
    assert_eq!(
        rules
            .iter()
            .map(|v| v["id"].as_str().unwrap())
            .collect::<Vec<_>>(),
        ["MD002", "MD003", "MD009", "MD010"]
    );
    assert!(stats.contains("with 4 rules"), "{stats}");
    assert!(!stats.contains("no metadata checks"));
    let (empty, stats) = run(&[
        "check",
        "src",
        "--cache",
        "--isolated",
        "--select",
        "metadata",
        "--format",
        "json",
        "--stats",
    ]);
    assert_eq!(empty, serde_json::json!([]));
    assert!(stats.contains("no metadata checks enabled"), "{stats}");
    assert!(stats.contains("with 0 rules"), "{stats}");
}

#[test]
fn lwc_relationships_follow_only_unambiguous_parent_fields() {
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path();
    project(root, &["ui", "core"]);
    write(root, "core/objects/Item__c/Item__c.object-meta.xml", "");
    for (field, xml) in [
        (
            "Owner__c",
            r#"<CustomField xmlns="http://soap.sforce.com/2006/04/metadata"><type>Lookup</type><referenceTo> Account </referenceTo></CustomField>"#,
        ),
        (
            "Other__c",
            "<CustomField><referenceTo>Lost__c</referenceTo></CustomField>",
        ),
        (
            "Any__c",
            "<CustomField><referenceTo>Account</referenceTo><referenceTo>Contact</referenceTo></CustomField>",
        ),
        ("Broken__c", "<CustomField>"),
        (
            "Wrong__c",
            "<Test><referenceTo>Account</referenceTo></Test>",
        ),
        (
            "Foreign__c",
            "<CustomField xmlns='foreign'><referenceTo>Account</referenceTo></CustomField>",
        ),
        (
            "Invalid__c",
            "<CustomField><referenceTo>A.B</referenceTo></CustomField>",
        ),
    ] {
        write(
            root,
            &format!("core/objects/Item__c/fields/{field}.field-meta.xml"),
            xml,
        );
    }
    write(
        root,
        "core/objects/Account/fields/ParentId.field-meta.xml",
        "<CustomField><referenceTo>Account</referenceTo></CustomField>",
    );
    write(
        root,
        "core/objects/Account/fields/Present__c.field-meta.xml",
        "",
    );
    let file = write(
        root,
        "ui/lwc/card/card.ts",
        r#"import a from '@salesforce/schema/Item__c.Owner__r.Parent.Parent.Lost__c';
import b from '@salesforce/schema/Item__c.Missing__r.Name';
import c from '@salesforce/schema/Item__c.Other__r.Name';
import d from '@salesforce/schema/Deleted__c.Parent__r.Name';
import e from '@salesforce/schema/Item__c.Owner__R.Present__c';
import f from '@salesforce/schema/Item__c.Owner__r.Parent.Parent.Parent.Lost__c';
import g from '@salesforce/schema/Item__c.Any__r.Lost__c';
import h from '@salesforce/schema/Item__c.Broken__r.Lost__c';
import i from '@salesforce/schema/Item__c.Wrong__r.Lost__c';
import j from '@salesforce/schema/Item__c.Foreign__r.Lost__c';
import k from '@salesforce/schema/Item__c.Invalid__r.Lost__c';
import l from '@salesforce/schema/Item__c..Lost__c';
import m from '@salesforce/schema/Item__c.Owner__r.Unknown.Lost__c';"#,
    );
    for (select, lines) in [
        ("MD009,MD010", vec![1, 2, 3, 4]),
        ("MD009", vec![3, 4]),
        ("MD010", vec![1, 2]),
    ] {
        let selected = select.split(',').map(str::to_owned).collect::<Vec<_>>();
        let ws =
            aplint::Workspace::with_selectors(Config::parse(SCHEMA, root).unwrap(), &selected, &[])
                .unwrap();
        let ds = ws.lint(&[&file]).unwrap().diagnostics;
        assert_eq!(
            ds.iter().map(|d| d.line).collect::<Vec<_>>(),
            lines,
            "{ds:?}"
        );
    }
}

#[test]
fn package_visibility_distinguishes_missing_edges_from_missing_source() {
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path();
    let config =
        format!("select=['metadata']\n{SCHEMA}\ncomplete-flows=true\ncomplete-apex-classes=true");
    let caller = root.join("ui");
    write(
        root,
        "core/Service.cls",
        "public class Service { @AuraEnabled public static void load() {} }",
    );
    write(root, "core/Child.flow-meta.xml", "<Flow/>");
    write(root, "core/objects/Thing__c/Thing__c.object-meta.xml", "");
    write(
        root,
        "core/objects/Account/fields/Color__c.field-meta.xml",
        "",
    );
    write(
        root,
        "core/objects/Account/fields/Lookup__c.field-meta.xml",
        "<CustomField><referenceTo>Account</referenceTo></CustomField>",
    );
    write(root, "ui/Local.cls", "class Local {}");
    write(
        root,
        "ui/Admin.permissionset-meta.xml",
        r#"<PermissionSet>
<classAccesses><apexClass>Service</apexClass></classAccesses>
<objectPermissions><object>Thing__c</object></objectPermissions>
<fieldPermissions><field>Account.Color__c</field></fieldPermissions>
<classAccesses><apexClass>Local</apexClass></classAccesses></PermissionSet>"#,
    );
    write(
        root,
        "ui/Caller.flow-meta.xml",
        r#"<Flow>
<actionCalls><actionType>apex</actionType><actionName>Service</actionName></actionCalls>
<subflows><flowName>Child</flowName></subflows></Flow>"#,
    );
    write(
        root,
        "ui/lwc/card/card.js",
        r#"import a from '@salesforce/apex/Service.load';
import b from '@salesforce/schema/Thing__c';
import c from '@salesforce/schema/Account.Color__c';
import d from '@salesforce/schema/Account.Lookup__r.Name';"#,
    );
    write(root, "middle/Other.cls", "class Other {}");
    let set = |ui: &str| {
        write(
            root,
            "sfdx-project.json",
            &format!(
                r#"{{
            "packageDirectories":[
                {{"path":"ui","package":"UI",{ui}}},
                {{"path":"core","package":"Core"}},
                {{"path":"middle","package":"Middle","dependencies":[{{"package":"Core"}}]}}
            ],"packageAliases":{{"Core@1":"04tCore","Middle":"0HoMiddle","X":"04tAmbiguous","Y":"04tAmbiguous"}}
        }}"#
            ),
        );
    };
    set(r#""dependencies":[]"#);
    assert!(
        workspace(root, &config)
            .lint(&[&caller])
            .unwrap()
            .diagnostics
            .is_empty()
    );
    let ws = workspace(root, &format!("{config}\ncheck-package-dependencies=true"));
    let scan = || ws.lint(&[&caller]).unwrap().diagnostics;
    let ds = scan();
    assert!(
        ds.iter().all(|d| d.message.contains("package 'Core'")),
        "{ds:?}"
    );
    let mut codes = ds.iter().map(|d| d.code.as_ref()).collect::<Vec<_>>();
    codes.sort();
    assert_eq!(
        codes,
        [
            "MD001", "MD002", "MD003", "MD004", "MD005", "MD006", "MD009", "MD010", "MD010"
        ]
    );
    for ui in [
        r#""dependencies":[{"package":"Core","versionNumber":"1.0.0.LATEST"}]"#,
        r#""dependencies":[{"package":"Core@1"}]"#,
        r#""dependencies":[{"package":"Middle"}]"#,
        r#""dependencies":[{"package":"0HoMiddle"}]"#,
        r#""dependencies":[{"subscriberPackageVersionId":"04tCore"}]"#,
        r#""orgDependent":true"#,
        r#""dependencies":[{"package":"External"}]"#,
        r#""dependencies":[{"package":"04tAmbiguous"}]"#,
    ] {
        set(ui);
        assert!(scan().is_empty(), "{ui}");
    }
    for ui in [
        r#""dependencies":[{"package":"UI"}]"#,
        r#""orgDependent":false"#,
    ] {
        set(ui);
        assert_eq!(scan().len(), 9, "{ui}");
    }
    project(root, &["ui", "core"]);
    assert!(scan().is_empty());
}
