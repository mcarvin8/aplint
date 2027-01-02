//! Explicit, project-scoped Salesforce source inventory. Ordinary lint scans do not
//! build this index. Paths identify declarations, not deployability or access rights.
use crate::config::Config;
use anyhow::Result;
use std::collections::{HashMap, HashSet};
use std::path::{Component, Path, PathBuf};

pub(crate) fn project_root(dir: &Path) -> Option<PathBuf> {
    dir.ancestors()
        .find(|d| d.join("sfdx-project.json").is_file())
        .map(Path::to_owned)
}

mod packages;
use packages::Packages;

pub(crate) struct Project {
    packages: Packages,
    pub paths: Vec<PathBuf>,
    pub namespace: Option<String>,
    pub dependencies: HashSet<String>,
    pub(crate) incomplete: bool,
}

impl Project {
    pub fn read(root: &Path) -> Result<Self> {
        Self::load(root, false)
    }

    fn load(root: &Path, visibility: bool) -> Result<Self> {
        let json: serde_json::Value =
            serde_json::from_slice(&std::fs::read(root.join("sfdx-project.json"))?)?;
        let dependencies = json["plugins"]["dependencies"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|dep| dep["namespace"].as_str())
            .map(|s| s.trim().to_ascii_lowercase())
            .collect();
        let namespace = json["namespace"]
            .as_str()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(str::to_ascii_lowercase);
        let packages = json["packageDirectories"]
            .as_array()
            .map_or(&[][..], Vec::as_slice);
        let paths: Vec<_> = packages
            .iter()
            .filter_map(|p| p["path"].as_str())
            .filter(|dir| !dir.is_empty())
            .filter(|dir| {
                Path::new(dir)
                    .components()
                    .all(|c| matches!(c, Component::Normal(_) | Component::CurDir))
            })
            .map(|dir| root.join(dir))
            .filter(|path| path.is_dir())
            .collect();
        let incomplete = paths.len() != packages.len();
        let packages = if visibility && !incomplete {
            Packages::build(&paths, packages, &json["packageAliases"])
        } else {
            Packages::default()
        };
        Ok(Self {
            packages,
            paths,
            namespace,
            dependencies,
            incomplete,
        })
    }
}

pub(crate) fn object_name(p: &Path) -> Option<&str> {
    let file = p.file_name()?.to_str()?;
    file.strip_suffix(".object-meta.xml")
        .or_else(|| file.strip_suffix(".object"))
}

/// Salesforce declarations supported by the source index.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
pub enum Kind {
    ApexClass,
    Object,
    Field,
    Flow,
}

fn declaration(path: &Path) -> Option<(Kind, String)> {
    let file = path.file_name()?.to_str()?;
    if let Some(name) = file.strip_suffix(".cls") {
        return Some((Kind::ApexClass, name.into()));
    }
    if let Some(name) = object_name(path) {
        return Some((Kind::Object, name.into()));
    }
    if let Some(name) = crate::flow::flow_name(file) {
        // Older exports can contain several numbered versions of the same Flow.
        // Duplicate API names remain ambiguous rather than being reported missing.
        let api_name = name
            .rsplit_once('-')
            .filter(|(_, version)| version.parse::<u32>().is_ok())
            .map_or(name, |(api, _)| api);
        return Some((Kind::Flow, api_name.into()));
    }
    let field = file.strip_suffix(".field-meta.xml")?;
    let fields = path.parent()?;
    if fields.file_name()? != "fields" {
        return None;
    }
    let object = fields.parent()?.file_name()?.to_str()?;
    Some((Kind::Field, format!("{object}.{field}")))
}

/// A source declaration with its original spelling and owning package.
#[derive(Debug, PartialEq, Eq)]
pub struct Definition {
    pub name: String,
    pub path: PathBuf,
    pub package: PathBuf,
}

/// Result of resolving a literal metadata reference.
#[derive(Debug, PartialEq, Eq)]
pub enum Resolution<'a> {
    Resolved(&'a Definition),
    External,
    Unknown,
    Missing,
}

type Key = (Kind, String);

/// One Salesforce project. Build once and reuse for all callers in its package directories.
pub struct Index {
    project: Project,
    entries: HashMap<Key, Vec<Definition>>,
    complete: HashSet<Kind>,
}

impl Index {
    /// Discover from any existing file or directory. Pass `&[]` for partial checkouts.
    /// Only assert completeness for kinds whose local source is fully checked in.
    /// Missing packages and filtered definitions weaken that assertion.
    pub fn discover(input: &Path, config: &Config, complete: &[Kind]) -> Result<Option<Self>> {
        let input = std::path::absolute(input)?;
        let start = if input.metadata()?.is_file() {
            input.parent().unwrap()
        } else {
            &input
        };
        let Some(root) = project_root(start) else {
            return Ok(None);
        };
        let mut project = Project::load(&root, config.check_package_dependencies)?;
        if project.paths.is_empty() {
            return Ok(None);
        }
        // Visit more specific packages first so overlapping roots retain the right owner.
        project
            .paths
            .sort_by_key(|p| std::cmp::Reverse(p.components().count()));
        let mut entries = HashMap::new();
        let mut seen = HashSet::new();
        let mut complete: HashSet<_> = complete.iter().copied().collect();
        if project.incomplete {
            complete.clear();
        }
        for package in &project.paths {
            if package
                .ancestors()
                .take_while(|p| *p != root)
                .any(Path::is_symlink)
            {
                complete.clear();
                continue;
            }
            let mut builder = ignore::WalkBuilder::new(package);
            let cfg = config.clone();
            builder.filter_entry(move |e| !cfg.is_excluded(e.path()));
            let mut owners = HashMap::new();
            for entry in builder.build() {
                let entry = entry?;
                let path = entry.path();
                if !entry.file_type().is_some_and(|t| t.is_file()) {
                    continue;
                }
                let Some((kind, name)) = declaration(path) else {
                    continue;
                };
                let dir = path.parent().unwrap();
                if !*owners
                    .entry(dir.to_owned())
                    .or_insert_with(|| project_root(dir).as_ref() == Some(&root))
                {
                    continue;
                }
                if !seen.insert(path.to_owned()) {
                    continue;
                }
                entries
                    .entry((kind, name.to_ascii_lowercase()))
                    .or_insert_with(Vec::new)
                    .push(Definition {
                        name,
                        path: path.to_owned(),
                        package: package.clone(),
                    });
            }
            if !complete.is_empty() {
                check_coverage(package, &seen, &mut complete)?;
            }
        }
        Ok(Some(Self {
            project,
            entries,
            complete,
        }))
    }

    // Editor events may introduce a second declaration or remove just one of
    // several duplicates. Preserve all candidates so close/delete is reversible.
    pub(crate) fn update(&mut self, path: &Path, open: bool) -> bool {
        let Some((kind, name)) = declaration(path) else {
            return false;
        };
        let Some(package) = self.project.paths.iter().find(|p| path.starts_with(p)) else {
            return false;
        };
        // A watcher can replace an indexed file or directory with a symlink.
        // Drop the old entry without following it outside the package.
        let linked = path
            .ancestors()
            .take_while(|p| p.starts_with(package))
            .any(Path::is_symlink);
        let key = (kind, name.to_ascii_lowercase());
        if !linked && (open || path.is_file()) {
            let definitions = self.entries.entry(key).or_default();
            if !definitions.iter().any(|d| d.path == path) {
                definitions.push(Definition {
                    name,
                    path: path.to_owned(),
                    package: package.clone(),
                });
            }
        } else if let Some(definitions) = self.entries.get_mut(&key) {
            definitions.retain(|d| d.path != path);
            if definitions.is_empty() {
                self.entries.remove(&key);
            }
        }
        true
    }

    pub(crate) fn hidden_package(&self, file: &Path, def: &Definition) -> Option<&str> {
        let owner = self
            .project
            .paths
            .iter()
            .find(|path| file.starts_with(path))?;
        self.project.packages.hidden(owner, &def.package)
    }

    /// Resolve a class, Flow, object or `Object.Field` API name in this project.
    /// Only local classes, Flows and custom `__c` names can yield `Missing`.
    pub fn resolve(&self, kind: Kind, reference: &str) -> Resolution<'_> {
        let name = reference.to_ascii_lowercase();
        let mut local = String::new();
        let mut external = false;
        let parts = match kind {
            Kind::Field => {
                let Some((object, field)) = name.split_once('.') else {
                    return Resolution::Unknown;
                };
                [Some(object), Some(field)]
            }
            _ => [None, Some(name.as_str())],
        };
        for part in parts.into_iter().flatten() {
            let (namespace, bare) = split_name(kind, part);
            if !identifier(bare) {
                return Resolution::Unknown;
            }
            if let Some(ns) = namespace {
                if !identifier(ns) {
                    return Resolution::Unknown;
                }
                if self.project.namespace.as_deref() != Some(ns) {
                    if !self.project.dependencies.contains(ns) {
                        return Resolution::Unknown;
                    }
                    external = true;
                }
            }
            if !local.is_empty() {
                local.push('.');
            }
            local.push_str(bare);
        }
        if external {
            return Resolution::External;
        }
        let custom = local.ends_with("__c");
        match self.entries.get(&(kind, local)).map(Vec::as_slice) {
            Some([def]) => Resolution::Resolved(def),
            Some(_) => Resolution::Unknown,
            None if !self.complete.contains(&kind) => Resolution::Unknown,
            None if matches!(kind, Kind::Field | Kind::Object) && !custom => Resolution::Unknown,
            None => Resolution::Missing,
        }
    }
}

pub(crate) fn identifier(s: &str) -> bool {
    s.starts_with(|c: char| c.is_ascii_alphabetic())
        && s.bytes().all(|c| c.is_ascii_alphanumeric() || c == b'_')
}

fn split_name(kind: Kind, part: &str) -> (Option<&str>, &str) {
    let qualified = match kind {
        Kind::ApexClass => part.split_once('.'),
        Kind::Flow => part.split_once("__"),
        Kind::Object | Kind::Field => part
            .split_once("__")
            .filter(|(_, rest)| rest.contains("__")),
    };
    match qualified {
        Some((ns, name)) => (Some(ns), name),
        None => (None, part),
    }
}

// Ignore filters silently omit files. Only check names for negative evidence when
// requested. Never read ignored source contents or follow links to other trees.
fn check_coverage(
    package: &Path,
    seen: &HashSet<PathBuf>,
    complete: &mut HashSet<Kind>,
) -> Result<()> {
    let walker = ignore::WalkBuilder::new(package)
        .standard_filters(false)
        .filter_entry(|e| e.file_name() != ".git")
        .build();
    for entry in walker {
        let entry = entry?;
        let path = entry.path();
        if entry.path_is_symlink() {
            complete.clear();
            break;
        }
        if seen.contains(path) {
            continue;
        }
        if let Some((kind, _)) = declaration(path) {
            complete.remove(&kind);
        }
    }
    Ok(())
}
