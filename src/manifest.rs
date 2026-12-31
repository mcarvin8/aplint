//! Scoping a run to the Apex, Flow, permission files, Aura and LWC bundles in a `package.xml`
//! manifest, such as one sfdx-git-delta writes for a pull request.
//!
//! Match Apex, Flow and permission files by name and LightningComponentBundle or AuraDefinitionBundle
//! by bundle directory. Matching is case-insensitive and supports a wildcard member.

use anyhow::{Context, Result, bail};
use std::collections::{HashMap, HashSet};
use std::path::Path;

/// The members of one metadata type.
#[derive(Debug, Default, Clone)]
struct Members {
    /// `<members>*</members>`.
    all: bool,
    /// Names, lowercased, to the name as written.
    names: HashMap<String, String>,
}

impl Members {
    fn matches(&self, name: &str) -> bool {
        self.all || self.names.contains_key(&name.to_ascii_lowercase())
    }
}

/// Metadata types the manifest is read for, in `Manifest::members` order.
const TYPES: [&str; 7] = [
    "ApexClass",
    "ApexTrigger",
    "Flow",
    "LightningComponentBundle",
    "AuraDefinitionBundle",
    "PermissionSet",
    "Profile",
];

/// The index in [`TYPES`] of the file at `path`, and its member name.
fn member(path: &Path) -> Option<(usize, &str)> {
    let file = path.file_name()?.to_str()?;
    if let Some(name) = crate::flow::flow_name(file) {
        return Some((2, name));
    }
    if let Some(name) = file.strip_suffix(".permissionset-meta.xml") {
        return Some((5, name));
    }
    if let Some(name) = file.strip_suffix(".profile-meta.xml") {
        return Some((6, name));
    }
    let stem = path.file_stem()?.to_str()?;
    match path.extension()?.to_str()? {
        "cls" => Some((0, stem)),
        "trigger" => Some((1, stem)),
        "html" | "cmp" => {
            let dir = path.parent()?;
            let name = dir.file_name()?.to_str()?;
            if matches!(name, "__tests__" | "__mocks__" | "node_modules") {
                return None;
            }
            match (
                dir.parent()?.file_name()?.to_str()?,
                path.extension()?.to_str()?,
            ) {
                ("lwc", "html") => Some((3, name)),
                ("aura", "cmp") if stem == name => Some((4, name)),
                _ => None,
            }
        }
        "js" | "ts" => crate::rules::lwc::bundle(path)
            .map(|name| (3, name))
            .or_else(|| crate::rules::aura::bundle(path).map(|name| (4, name))),
        _ => None,
    }
}

/// The supported metadata members of one or more manifests.
#[derive(Debug, Default, Clone)]
pub struct Manifest {
    /// One per [`TYPES`] entry.
    members: [Members; TYPES.len()],
    // These files are CPD inputs, not lint targets. Keep them out of the
    // ordinary check command's empty-manifest and missing-member warnings.
    pages: Members,
    components: Members,
}

impl Manifest {
    /// Parses a `package.xml` document.
    pub fn parse(xml: &str) -> Result<Self> {
        let doc = roxmltree::Document::parse(xml)?;
        let root = doc.root_element();
        if root.tag_name().name() != "Package" {
            bail!(
                "expected a <Package> manifest, found <{}>",
                root.tag_name().name()
            );
        }
        let mut m = Manifest::default();
        m.add(&doc);
        Ok(m)
    }

    /// Reads and merges the manifests at `paths`.
    pub fn load(paths: &[impl AsRef<Path>]) -> Result<Self> {
        let mut m = Manifest::default();
        for p in paths {
            let p = p.as_ref();
            let xml = std::fs::read_to_string(p)
                .with_context(|| format!("cannot read manifest {}", p.display()))?;
            let one =
                Self::parse(&xml).with_context(|| format!("invalid manifest {}", p.display()))?;
            m.merge(one);
        }
        Ok(m)
    }

    fn add(&mut self, doc: &roxmltree::Document) {
        /// The trimmed text of `n`'s child elements named `tag`.
        fn children<'a>(n: roxmltree::Node<'a, '_>, tag: &str) -> Vec<&'a str> {
            n.children()
                .filter(|c| c.is_element() && c.tag_name().name() == tag)
                .filter_map(|c| c.text())
                .map(str::trim)
                .collect()
        }
        for types in doc
            .root_element()
            .children()
            .filter(|c| c.is_element() && c.tag_name().name() == "types")
        {
            let members = match children(types, "name").first().copied() {
                Some("ApexPage") => &mut self.pages,
                Some("ApexComponent") => &mut self.components,
                Some(kind) => {
                    let Some(i) = TYPES.iter().position(|&t| t == kind) else {
                        continue;
                    };
                    &mut self.members[i]
                }
                None => continue,
            };
            for name in children(types, "members") {
                if name == "*" {
                    members.all = true;
                } else if !name.is_empty() {
                    members
                        .names
                        .insert(name.to_ascii_lowercase(), name.to_string());
                }
            }
        }
    }

    fn merge(&mut self, other: Manifest) {
        for (mine, theirs) in self.members.iter_mut().zip(other.members).chain([
            (&mut self.pages, other.pages),
            (&mut self.components, other.components),
        ]) {
            mine.all |= theirs.all;
            mine.names.extend(theirs.names);
        }
    }

    pub(crate) fn includes_cpd(&self, path: &Path) -> bool {
        if crate::rules::metadata::permission_tag(path).is_some() {
            return self.includes(path);
        }
        // Scope metadata sidecars like their source files, even when the source
        // itself is absent. Keep this mapping local to CPD.
        let source = path
            .file_name()
            .and_then(|s| s.to_str())
            .and_then(|s| s.strip_suffix("-meta.xml"))
            .map(|name| path.with_file_name(name));
        let path = source.as_deref().unwrap_or(path);
        let members = match path.extension().and_then(|s| s.to_str()) {
            Some("page") => &self.pages,
            Some("component") => &self.components,
            _ => return self.includes(path),
        };
        path.file_stem()
            .and_then(|s| s.to_str())
            .is_some_and(|name| members.matches(name))
    }

    /// True if the manifest lists no supported lint targets.
    pub fn is_empty(&self) -> bool {
        self.members.iter().all(|m| !m.all && m.names.is_empty())
    }

    /// True if the manifest includes the file or its Lightning bundle.
    pub fn includes(&self, path: &Path) -> bool {
        member(path).is_some_and(|(i, name)| self.members[i].matches(name))
    }

    /// Named members with no file among `files`, as `ApexClass Foo`, sorted.
    pub fn missing(&self, files: &[impl AsRef<Path>]) -> Vec<String> {
        let mut found: [HashSet<String>; TYPES.len()] = Default::default();
        for (i, name) in files.iter().filter_map(|f| member(f.as_ref())) {
            found[i].insert(name.to_ascii_lowercase());
        }
        let mut out = vec![];
        for ((members, kind), found) in self.members.iter().zip(TYPES).zip(&found) {
            let mut names: Vec<&String> = members
                .names
                .iter()
                .filter(|(k, _)| !found.contains(*k))
                .map(|(_, v)| v)
                .collect();
            names.sort();
            out.extend(names.into_iter().map(|n| format!("{kind} {n}")));
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const XML: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<Package xmlns="http://soap.sforce.com/2006/04/metadata">
    <types>
        <members>AccountService</members>
        <members> Foo_Test </members>
        <!-- a comment -->
        <name>ApexClass</name>
    </types>
    <types>
        <members>*</members>
        <name>ApexTrigger</name>
    </types>
    <types>
        <members>Bar</members>
        <name>ApexPage</name>
    </types>
    <types>
        <members>Order_Flow</members>
        <members>Other_Flow</members>
        <name>Flow</name>
    </types>
    <version>62.0</version>
</Package>"#;

    #[test]
    fn matches_classes_and_triggers() {
        let m = Manifest::parse(XML).unwrap();
        assert!(!m.is_empty());
        assert!(m.includes(Path::new("force-app/classes/AccountService.cls")));
        assert!(m.includes(Path::new("accountservice.cls")));
        assert!(m.includes(Path::new("x/foo_test.cls")));
        assert!(!m.includes(Path::new("Other.cls")));
        // A page of that name isn't a class, and a class name doesn't match a trigger.
        assert!(!m.includes(Path::new("Bar.cls")));
        assert!(m.includes(Path::new("AnyTrigger.trigger")));
        assert!(!m.includes(Path::new("AccountService.cls-meta.xml")));
        assert!(!m.includes(Path::new("AccountService")));
        assert!(m.includes(Path::new("flows/order_flow.flow-meta.xml")));
        assert!(m.includes(Path::new("flows/Order_Flow.flow")));
        assert!(!m.includes(Path::new("flows/Order_Flow.cls")));
        assert!(!m.includes(Path::new("flows/Third.flow-meta.xml")));
    }

    #[test]
    fn reports_missing_members() {
        let m = Manifest::parse(XML).unwrap();
        assert_eq!(
            m.missing(&[
                Path::new("a/ACCOUNTSERVICE.cls"),
                Path::new("t.trigger"),
                Path::new("f/Order_Flow.flow-meta.xml"),
                Path::new("Other_Flow.cls"),
            ]),
            vec!["ApexClass Foo_Test", "Flow Other_Flow"]
        );
    }

    #[test]
    fn merges_and_detects_empty() {
        let none = Manifest::parse(
            "<Package><types><members>P</members><name>ApexPage</name></types></Package>",
        )
        .unwrap();
        assert!(none.is_empty());
        let mut m = none.clone();
        m.merge(
            Manifest::parse(
                "<Package><types><members>T</members><name>ApexTrigger</name></types></Package>",
            )
            .unwrap(),
        );
        assert!(!m.is_empty());
        assert!(m.includes(Path::new("t.trigger")));
        assert!(!m.includes(Path::new("t.cls")));
    }

    #[test]
    fn rejects_other_documents() {
        assert!(Manifest::parse("<CustomObject/>").is_err());
        assert!(Manifest::parse("not xml").is_err());
    }
}
