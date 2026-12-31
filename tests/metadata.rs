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
