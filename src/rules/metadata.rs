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

pub(super) struct MissingApexClass;

impl Rule for MissingApexClass {
    fn meta(&self) -> &'static Meta {
        &Meta {
            code: "MD001",
            name: "MissingApexClass",
            category: Category::Metadata,
            severity: Severity::Warning,
            description: "A permission set or profile references a missing local Apex class.",
            kinds: &[],
        }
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

#[derive(Default)]
pub(crate) struct Access {
    by_file: HashMap<PathBuf, Arc<Index>>,
}

impl Access {
    /// Group only the selected callers. Each index still sees its whole project.
    pub fn prepare(&mut self, files: &[PathBuf], config: &Config) -> Result<()> {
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
                    let index = Index::discover(e.key(), config, &[Kind::ApexClass])?;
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
        let meta = MissingApexClass.meta();
        for access in root.children().filter(|n| tag(n, "classAccesses")) {
            for value in access.children().filter(|n| tag(n, "apexClass")) {
                // Never interpret a fragment of mixed XML content as a class name.
                let mut children = value.children();
                let Some(text) = children.next().filter(|n| n.is_text()) else {
                    continue;
                };
                if children.next().is_some() {
                    continue;
                }
                let name = text.text().unwrap().trim();
                if index.resolve(Kind::ApexClass, name) != Resolution::Missing {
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
                        "Apex class '{name}' was not found in the project's package directories."
                    ),
                });
            }
        }
    }
}
