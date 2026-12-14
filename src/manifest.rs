//! Scoping a run to the Apex classes and triggers in a `package.xml` manifest,
//! such as one sfdx-git-delta writes for a pull request.
//!
//! Only `ApexClass` and `ApexTrigger` members matter: a member matches a
//! `.cls` or `.trigger` file with the same name (case-insensitive, like Apex),
//! and `*` matches every file of that type.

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

/// The Apex members of one or more manifests.
#[derive(Debug, Default, Clone)]
pub struct Manifest {
    classes: Members,
    triggers: Members,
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
            let members = match children(types, "name").first() {
                Some(&"ApexClass") => &mut self.classes,
                Some(&"ApexTrigger") => &mut self.triggers,
                _ => continue,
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
        for (mine, theirs) in [
            (&mut self.classes, other.classes),
            (&mut self.triggers, other.triggers),
        ] {
            mine.all |= theirs.all;
            mine.names.extend(theirs.names);
        }
    }

    /// True if the manifest lists no Apex classes or triggers.
    pub fn is_empty(&self) -> bool {
        [&self.classes, &self.triggers]
            .iter()
            .all(|m| !m.all && m.names.is_empty())
    }

    /// True if the file at `path` is a class or trigger the manifest lists.
    pub fn includes(&self, path: &Path) -> bool {
        let Some(stem) = path.file_stem().and_then(|s| s.to_str()) else {
            return false;
        };
        match path.extension().and_then(|e| e.to_str()) {
            Some("cls") => self.classes.matches(stem),
            Some("trigger") => self.triggers.matches(stem),
            _ => false,
        }
    }

    /// Named members with no file among `files`, as `ApexClass Foo`, sorted.
    pub fn missing(&self, files: &[impl AsRef<Path>]) -> Vec<String> {
        let mut found: [HashSet<String>; 2] = Default::default();
        for f in files {
            let f = f.as_ref();
            let i = match f.extension().and_then(|e| e.to_str()) {
                Some("cls") => 0,
                Some("trigger") => 1,
                _ => continue,
            };
            if let Some(stem) = f.file_stem().and_then(|s| s.to_str()) {
                found[i].insert(stem.to_ascii_lowercase());
            }
        }
        let mut out = vec![];
        for (members, kind, found) in [
            (&self.classes, "ApexClass", &found[0]),
            (&self.triggers, "ApexTrigger", &found[1]),
        ] {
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
    }

    #[test]
    fn reports_missing_members() {
        let m = Manifest::parse(XML).unwrap();
        assert_eq!(
            m.missing(&[Path::new("a/ACCOUNTSERVICE.cls"), Path::new("t.trigger")]),
            vec!["ApexClass Foo_Test"]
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
