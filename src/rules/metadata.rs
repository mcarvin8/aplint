//! Workspace-only checks for Salesforce permission metadata.
use super::{Category, Meta, Rule};
use crate::{
    config::Config,
    diagnostic::{Diagnostic, Severity},
    metadata::{Index, Kind, Resolution, project_root},
};
use anyhow::Result;
use std::{
    collections::HashMap,
    path::{Path, PathBuf},
    sync::Arc,
};

struct Permission {
    meta: &'static Meta,
    kind: Kind,
    group: &'static str,
    element: &'static str,
    label: &'static str,
}

impl Rule for Permission {
    fn meta(&self) -> &'static Meta {
        self.meta
    }
}

static PERMISSIONS: &[Permission] = &[
    Permission {
        meta: &Meta {
            code: "MD001",
            name: "MissingApexClass",
            category: Category::Metadata,
            severity: Severity::Warning,
            description: "A permission set or profile references a missing local Apex class.",
            kinds: &[],
        },
        kind: Kind::ApexClass,
        group: "classAccesses",
        element: "apexClass",
        label: "Apex class",
    },
    Permission {
        meta: &Meta {
            code: "MD002",
            name: "MissingCustomObject",
            category: Category::Metadata,
            severity: Severity::Warning,
            description: "A permission set or profile references a missing local custom object.",
            kinds: &[],
        },
        kind: Kind::Object,
        group: "objectPermissions",
        element: "object",
        label: "Custom object",
    },
    Permission {
        meta: &Meta {
            code: "MD003",
            name: "MissingCustomField",
            category: Category::Metadata,
            severity: Severity::Warning,
            description: "A permission set or profile references a missing local custom field.",
            kinds: &[],
        },
        kind: Kind::Field,
        group: "fieldPermissions",
        element: "field",
        label: "Custom field",
    },
];

pub(super) fn rules() -> impl Iterator<Item = &'static dyn Rule> {
    PERMISSIONS.iter().map(|p| p as &dyn Rule)
}

pub(crate) fn enabled(config: &Config, code: &str) -> bool {
    match code {
        "MD001" => config.complete_apex_classes,
        "MD002" => config.complete_custom_objects,
        "MD003" => config.complete_custom_fields,
        _ => false,
    }
}

// A standard object need not have a file. For a custom parent require a unique
// source-format declaration before reporting a missing decomposed field.
fn checkable_parent(index: &Index, name: &str) -> bool {
    let Some((parent, _)) = name.split_once('.') else {
        return false;
    };
    let custom = parent.contains("__");
    if custom && !parent.to_ascii_lowercase().ends_with("__c") {
        return false;
    }
    match index.resolve(Kind::Object, parent) {
        Resolution::Resolved(def) => def.path.extension().is_some_and(|ext| ext == "xml"),
        Resolution::Unknown => !custom,
        _ => false,
    }
}

fn root_tag(path: &Path) -> Option<&'static str> {
    let file = path.file_name()?.to_str()?;
    if file.ends_with(".permissionset-meta.xml") {
        Some("PermissionSet")
    } else if file.ends_with(".profile-meta.xml") {
        Some("Profile")
    } else {
        None
    }
}

pub(crate) fn applies(path: &Path) -> bool {
    root_tag(path).is_some()
}

pub(crate) struct Access {
    checks: Vec<&'static Permission>,
    by_file: HashMap<PathBuf, Arc<Index>>,
}

impl Access {
    pub fn new(config: &Config, rules: &[&dyn Rule]) -> Option<Box<Self>> {
        let checks: Vec<_> = PERMISSIONS
            .iter()
            .filter(|p| enabled(config, p.meta.code))
            .filter(|p| rules.iter().any(|r| r.meta().code == p.meta.code))
            .collect();
        if checks.is_empty() {
            return None;
        }
        Some(Box::new(Self {
            checks,
            by_file: HashMap::new(),
        }))
    }

    /// Group only the selected callers. Each index still sees its whole project.
    pub fn prepare(&mut self, files: &[PathBuf], config: &Config) -> Result<()> {
        let complete: Vec<_> = self.checks.iter().map(|p| p.kind).collect();
        let mut projects = HashMap::new();
        for file in files.iter().filter(|p| applies(p)) {
            let absolute = std::path::absolute(file)?;
            let Some(root) = absolute.parent().and_then(project_root) else {
                continue;
            };
            let entry = projects.entry(root);
            let index = match entry {
                std::collections::hash_map::Entry::Occupied(e) => e.into_mut(),
                std::collections::hash_map::Entry::Vacant(e) => {
                    let index = Index::discover(e.key(), config, &complete)?;
                    e.insert(index.map(Arc::new))
                }
            };
            if let Some(index) = index {
                self.by_file.insert(file.clone(), Arc::clone(index));
            }
        }
        Ok(())
    }

    pub fn scan(&self, path: &str, src: &str, out: &mut Vec<Diagnostic>) {
        let file = Path::new(path);
        let Some(index) = self.by_file.get(file) else {
            return;
        };
        let Ok(doc) = roxmltree::Document::parse(src) else {
            return;
        };
        let root = doc.root_element();
        if Some(root.tag_name().name()) != root_tag(file) {
            return;
        }
        let ns = root.tag_name().namespace();
        if !matches!(ns, None | Some("http://soap.sforce.com/2006/04/metadata")) {
            return;
        }
        let tag = |n: &roxmltree::Node<'_, '_>, name: &str| {
            n.tag_name().name() == name && n.tag_name().namespace() == ns
        };
        for access in root.children().filter(|n| n.is_element()) {
            let Some(check) = self.checks.iter().find(|p| tag(&access, p.group)) else {
                continue;
            };
            let meta = check.meta;
            for value in access.children().filter(|n| tag(n, check.element)) {
                // Never interpret a fragment of mixed XML content as a class name.
                let mut children = value.children();
                let Some(text) = children.next().filter(|n| n.is_text()) else {
                    continue;
                };
                if children.next().is_some() {
                    continue;
                }
                let name = text.text().unwrap().trim();
                if index.resolve(check.kind, name) != Resolution::Missing {
                    continue;
                }
                if check.kind == Kind::Field && !checkable_parent(index, name) {
                    continue;
                }
                let range = text.range();
                let raw = &src[range.clone()];
                let offset = range.end
                    - raw
                        .strip_prefix("<![CDATA[")
                        .unwrap_or(raw)
                        .trim_start()
                        .len();
                let pos = doc.text_pos_at(offset);
                out.push(Diagnostic {
                    path: path.into(),
                    line: pos.row as usize,
                    column: pos.col as usize,
                    code: meta.code.into(),
                    rule: meta.name.into(),
                    category: meta.category.as_str(),
                    severity: meta.severity,
                    message: format!(
                        "{} '{name}' was not found in the project's package directories.",
                        check.label
                    ),
                });
            }
        }
    }
}
