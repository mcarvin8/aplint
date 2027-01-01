//! Workspace-only checks for Salesforce metadata references.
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
    sync::{Arc, Mutex},
};

mod lwc;

struct Reference {
    meta: &'static Meta,
    kind: Kind,
    group: &'static str,
    element: &'static str,
    label: &'static str,
}

impl Rule for Reference {
    fn meta(&self) -> &'static Meta {
        self.meta
    }
}

static REFERENCES: &[Reference] = &[
    Reference {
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
    Reference {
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
    Reference {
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
    Reference {
        meta: &Meta {
            code: "MD004",
            name: "MissingFlowApexAction",
            category: Category::Metadata,
            severity: Severity::Warning,
            description: "A Flow Apex action references a missing local Apex class.",
            kinds: &[],
        },
        kind: Kind::ApexClass,
        group: "actionCalls",
        element: "actionName",
        label: "Apex class",
    },
    Reference {
        meta: &Meta {
            code: "MD005",
            name: "MissingSubflow",
            category: Category::Metadata,
            severity: Severity::Warning,
            description: "A subflow call references a missing local Flow.",
            kinds: &[],
        },
        kind: Kind::Flow,
        group: "subflows",
        element: "flowName",
        label: "Flow",
    },
];

impl Reference {
    fn is_flow(&self) -> bool {
        matches!(self.group, "actionCalls" | "subflows")
    }
}

pub(super) fn rules() -> impl Iterator<Item = &'static dyn Rule> {
    REFERENCES
        .iter()
        .map(|p| p as &dyn Rule)
        .chain(lwc::rules())
}

pub(crate) fn enabled(config: &Config, code: &str) -> bool {
    match code {
        "MD001" | "MD004" | "MD006" | "MD007" | "MD008" => config.complete_apex_classes,
        "MD005" => config.complete_flows,
        "MD002" | "MD009" => config.complete_custom_objects,
        "MD003" | "MD010" => config.complete_custom_fields,
        _ => false,
    }
}

// A standard object need not have a file. For a custom parent require a unique
// source-format declaration before reporting a missing decomposed field.
fn checkable_parent(index: &Caller, name: &str) -> bool {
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

pub(crate) fn permission_tag(path: &Path) -> Option<&'static str> {
    let file = path.file_name()?.to_str()?;
    if file.ends_with(".permissionset-meta.xml") {
        Some("PermissionSet")
    } else if file.ends_with(".profile-meta.xml") {
        Some("Profile")
    } else {
        None
    }
}

fn root_tag(path: &Path) -> Option<&'static str> {
    permission_tag(path)
        .or_else(|| crate::flow::flow_name(path.file_name()?.to_str()?).map(|_| "Flow"))
}

// A fragment of mixed XML content is not a literal reference or action type.
fn literal<'a, 'input>(value: roxmltree::Node<'a, 'input>) -> Option<roxmltree::Node<'a, 'input>> {
    value
        .first_child()
        .filter(|n| n.is_text())
        .filter(|n| n.next_sibling().is_none())
}

// Cache only the lookups a caller actually performed, including negative lookups.
// Replaying these against a fresh index detects creations, ambiguity and lost coverage.
#[derive(Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub(crate) struct Dependency {
    kind: Kind,
    name: String,
    target: Target,
}

#[derive(Clone, PartialEq, serde::Serialize, serde::Deserialize)]
enum Target {
    Resolved(PathBuf, Option<String>, Option<String>),
    Missing,
    Unknown,
    External,
}

#[derive(Default)]
struct Sources(Mutex<HashMap<PathBuf, Option<Arc<str>>>>);

impl Sources {
    fn read(&self, path: &Path) -> Option<Arc<str>> {
        self.0
            .lock()
            .unwrap()
            .entry(path.to_owned())
            .or_insert_with(|| std::fs::read_to_string(path).ok().map(Arc::from))
            .clone()
    }
}

struct Caller {
    file: PathBuf,
    index: Arc<Index>,
    sources: Arc<Sources>,
    dependencies: Option<Mutex<Vec<Dependency>>>,
}

impl Caller {
    fn resolve(&self, kind: Kind, name: &str) -> Resolution<'_> {
        self.lookup(kind, name, false)
    }

    fn lookup(&self, kind: Kind, name: &str, body: bool) -> Resolution<'_> {
        let result = self.index.resolve(kind, name);
        if let Some(log) = &self.dependencies {
            log.lock().unwrap().push(Dependency {
                kind,
                name: name.into(),
                target: self.target(&result, body),
            });
        }
        result
    }

    fn package_issue(&self, resolution: &Resolution<'_>) -> Option<String> {
        let Resolution::Resolved(def) = resolution else {
            return None;
        };
        let package = self.index.hidden_package(&self.file, def)?;
        Some(format!(
            "'{}' belongs to package '{package}', which is not a declared dependency of the calling package.",
            def.name
        ))
    }

    fn target(&self, result: &Resolution<'_>, body: bool) -> Target {
        use sha2::{Digest, Sha256};
        match result {
            Resolution::Resolved(def) => Target::Resolved(
                def.path.clone(),
                self.package_issue(result),
                body.then(|| {
                    self.sources.read(&def.path).map_or_else(String::new, |s| {
                        format!("{:x}", Sha256::digest(s.as_bytes()))
                    })
                }),
            ),
            Resolution::Missing => Target::Missing,
            Resolution::Unknown => Target::Unknown,
            Resolution::External => Target::External,
        }
    }

    fn matches(&self, dep: &Dependency) -> bool {
        let result = self.index.resolve(dep.kind, &dep.name);
        let body = matches!(dep.target, Target::Resolved(_, _, Some(_)));
        self.target(&result, body) == dep.target
    }
}

pub(crate) struct Scanner {
    imports: Option<lwc::Checks>,
    checks: Vec<&'static Reference>,
    by_file: HashMap<PathBuf, Caller>,
}

impl Scanner {
    pub fn new(rules: &[&dyn Rule]) -> Option<Box<Self>> {
        if !rules
            .iter()
            .any(|rule| rule.meta().category == Category::Metadata)
        {
            return None;
        }
        let checks: Vec<_> = REFERENCES
            .iter()
            .filter(|p| rules.iter().any(|r| r.meta().code == p.meta.code))
            .collect();
        let imports = lwc::Checks::new(rules);
        Some(Box::new(Self {
            checks,
            imports,
            by_file: HashMap::new(),
        }))
    }

    pub fn applies(&self, path: &Path) -> bool {
        self.checks_lwc(path)
            || root_tag(path)
                .is_some_and(|tag| self.checks.iter().any(|c| c.is_flow() == (tag == "Flow")))
    }

    pub(crate) fn checks_lwc(&self, path: &Path) -> bool {
        self.imports.is_some() && super::lwc::bundle(path).is_some()
    }

    pub(crate) fn check_import(
        &self,
        path: &str,
        import: &oxc_ast::ast::ImportDeclaration<'_>,
        options: &super::options::Options,
    ) -> Option<(&'static Meta, String)> {
        self.imports
            .as_ref()?
            .check(self.by_file.get(Path::new(path))?, import, options)
    }

    pub(crate) fn dependencies(&self, path: &Path) -> Option<Vec<Dependency>> {
        Some(
            self.by_file
                .get(path)?
                .dependencies
                .as_ref()?
                .lock()
                .unwrap()
                .clone(),
        )
    }

    pub(crate) fn reusable(&self, path: &Path, previous: Option<&[Dependency]>) -> bool {
        match (self.by_file.get(path), previous) {
            (Some(caller), Some(deps)) => deps.iter().all(|dep| caller.matches(dep)),
            (None, None) => true,
            _ => false,
        }
    }

    fn inventories(&self) -> Vec<Kind> {
        let mut complete: Vec<_> = self.checks.iter().map(|p| p.kind).collect();
        if let Some(imports) = &self.imports {
            complete.extend_from_slice(&imports.kinds);
        }
        complete
    }

    /// Group only the selected callers. Each index still sees its whole project.
    pub fn prepare(&mut self, files: &[PathBuf], config: &Config, cached: bool) -> Result<()> {
        let sources = Arc::new(Sources::default());
        let complete = self.inventories();
        let mut projects = HashMap::new();
        for file in files {
            if !self.applies(file) {
                continue;
            }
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
                self.by_file.insert(
                    file.clone(),
                    Caller {
                        file: absolute,
                        index: Arc::clone(index),
                        sources: Arc::clone(&sources),
                        dependencies: cached.then(Mutex::default),
                    },
                );
            }
        }
        Ok(())
    }

    pub fn scan(&self, path: &str, doc: &roxmltree::Document<'_>, out: &mut Vec<Diagnostic>) {
        let file = Path::new(path);
        let Some(index) = self.by_file.get(file) else {
            return;
        };
        let src = doc.input_text();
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
        let flow = root.tag_name().name() == "Flow";
        for access in root.children().filter(|n| n.is_element()) {
            let Some(check) = self
                .checks
                .iter()
                .find(|p| p.is_flow() == flow && tag(&access, p.group))
            else {
                continue;
            };
            if check.group == "actionCalls" {
                let mut types = access.children().filter(|n| tag(n, "actionType"));
                let Some(action) = types.next().and_then(literal) else {
                    continue;
                };
                if types.next().is_some() || action.text().map(str::trim) != Some("apex") {
                    continue;
                }
            }
            let meta = check.meta;
            for value in access.children().filter(|n| tag(n, check.element)) {
                let Some(text) = literal(value) else { continue };
                let name = text.text().unwrap().trim();
                // Managed action names can use a package prefix instead of a dotted class name.
                if check.group == "actionCalls" && name.contains("__") {
                    continue;
                }
                let result = index.resolve(check.kind, name);
                let message = if let Some(issue) = index.package_issue(&result) {
                    issue
                } else {
                    if result != Resolution::Missing {
                        continue;
                    }
                    if check.kind == Kind::Field && !checkable_parent(index, name) {
                        continue;
                    }
                    format!(
                        "{} '{name}' was not found in the project's package directories.",
                        check.label
                    )
                };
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
                    message,
                });
            }
        }
    }
}

/// One project-mode snapshot. Only editor linters borrowing the workspace
/// share the index. No linter can outlive a mutable update.
pub(crate) struct Editor {
    root: PathBuf,
    index: Arc<Index>,
    sources: Arc<Sources>,
}

impl Editor {
    pub(crate) fn new(root: &Path, scanner: &Scanner, config: &Config) -> Result<Option<Self>> {
        if !root.join("sfdx-project.json").is_file() {
            return Ok(None);
        }
        Ok(
            Index::discover(root, config, &scanner.inventories())?.map(|index| Self {
                root: root.to_owned(),
                index: Arc::new(index),
                sources: Arc::default(),
            }),
        )
    }

    fn owns(&self, path: &Path) -> bool {
        path.parent().and_then(project_root).as_ref() == Some(&self.root)
    }

    pub(crate) fn update(&mut self, path: &Path, text: Option<&str>) -> bool {
        if !self.owns(path) {
            return false;
        }
        let index = Arc::get_mut(&mut self.index).expect("no active editor scan");
        if !index.update(path, text.is_some()) {
            return false;
        }
        let mut sources = self.sources.0.lock().unwrap();
        if let Some(text) = text {
            sources.insert(path.to_owned(), Some(Arc::from(text)));
        } else {
            sources.remove(path);
        }
        true
    }

    pub(crate) fn attach(&self, scanner: &mut Scanner, path: &Path) {
        if scanner.applies(path) && self.owns(path) {
            scanner.by_file.insert(
                path.to_owned(),
                Caller {
                    file: path.to_owned(),
                    index: self.index.clone(),
                    sources: self.sources.clone(),
                    dependencies: None,
                },
            );
        }
    }
}
