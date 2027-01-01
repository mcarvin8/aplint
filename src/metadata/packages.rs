//! Local package reachability. A package version is not a namespace.
use serde_json::Value;
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};

#[derive(Default)]
pub(super) struct Packages {
    names: HashMap<PathBuf, String>,
    visible: HashMap<String, HashSet<String>>,
}

impl Packages {
    pub(super) fn build(paths: &[PathBuf], dirs: &[Value], aliases: &Value) -> Self {
        let mut names = HashMap::new();
        let mut nodes = HashMap::new();
        for (path, dir) in paths.iter().zip(dirs) {
            let Some(name) = dir["package"].as_str().filter(|s| !s.is_empty()) else {
                continue;
            };
            // Duplicate package names or owners cannot identify a unique version.
            if names.insert(path.clone(), name.to_owned()).is_some()
                || nodes.insert(name, dir).is_some()
            {
                return Self::default();
            }
        }
        let mut visible = HashMap::new();
        for &name in nodes.keys() {
            if let Some(reachable) = closure(name, &nodes, aliases) {
                visible.insert(name.to_owned(), reachable);
            }
        }
        Self { names, visible }
    }

    pub(super) fn hidden(&self, owner: &Path, target: &Path) -> Option<&str> {
        let visible = self.visible.get(self.names.get(owner)?)?;
        let name = self.names.get(target)?;
        (!visible.contains(name)).then_some(name)
    }
}

// If an edge cannot be attributed locally, its transitive dependencies are unknown.
fn closure(start: &str, nodes: &HashMap<&str, &Value>, aliases: &Value) -> Option<HashSet<String>> {
    let mut seen = HashSet::new();
    let mut pending = vec![start.to_owned()];
    while let Some(name) = pending.pop() {
        if !seen.insert(name.clone()) {
            continue;
        }
        let dir = nodes.get(name.as_str())?;
        if dir["orgDependent"] == true {
            return None;
        }
        let Some(deps) = dir.get("dependencies") else {
            continue;
        };
        for dep in deps.as_array()? {
            let raw = dep["package"]
                .as_str()
                .or_else(|| dep["subscriberPackageVersionId"].as_str())?;
            let alias = if raw.starts_with("04t") || raw.starts_with("0Ho") {
                let mut matches = aliases
                    .as_object()?
                    .iter()
                    .filter(|(_, id)| id.as_str() == Some(raw));
                let (key, _) = matches.next()?;
                if matches.next().is_some() {
                    return None;
                }
                key.as_str()
            } else {
                raw
            };
            // A version alias can be associated with a package only if its base is local.
            let base = alias.split_once('@').map_or(alias, |(base, _)| base);
            pending.push(base.to_owned());
        }
    }
    Some(seen)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn ambiguous_owners_and_aliases_cannot_prove_isolation() {
        let from = Path::new("app");
        let to = Path::new("lib");
        for (extra, label) in [("third", "Lib"), ("lib", "Third")] {
            let paths = [from.to_owned(), to.to_owned(), extra.into()];
            let packages = Packages::build(
                &paths,
                &[
                    json!({"package":"App"}),
                    json!({"package":"Lib"}),
                    json!({"package":label}),
                ],
                &Value::Null,
            );
            assert_eq!(packages.hidden(from, to), None);
        }
        let paths = [from.to_owned(), to.to_owned()];
        for dep in ["04tOther", "0HoOther", "Unmapped", "Other@2"] {
            let packages = Packages::build(
                &paths,
                &[
                    json!({"package":"App","dependencies":[{"package":dep}]}),
                    json!({"package":"Lib"}),
                ],
                &json!({}),
            );
            assert_eq!(packages.hidden(from, to), None);
        }
    }
}
