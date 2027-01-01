//! The disk snapshot is overlaid by open buffers. Cache unresolved facts so an
//! edit can remove declarations and callers without reparsing unchanged classes.
use super::*;
use crate::project::Project;

pub(super) struct EditorIndex {
    metadata: Option<crate::rules::metadata::Editor>,
    root: PathBuf,
    schema: ApexSources,
    controllers: Vec<String>,
    apex: HashMap<PathBuf, Project>,
    flows: HashMap<PathBuf, String>,
    resolved: std::sync::OnceLock<Project>,
    needs_apex: bool,
    needs_flows: bool,
}

fn replace<T>(map: &mut HashMap<PathBuf, T>, path: &Path, value: Option<T>) {
    if let Some(value) = value {
        map.insert(path.to_owned(), value);
    } else {
        map.remove(path);
    }
}

impl EditorIndex {
    fn resolve(&self, linter: &mut Linter<'_>, path: &Path, preview: Option<&str>) {
        let mut project = self
            .apex
            .par_iter()
            .filter(|(p, _)| preview.is_none() || *p != path)
            .map(|(_, facts)| facts.clone())
            .reduce(Project::default, Project::merge);
        if let Some(file) = preview.and_then(|s| ApexFile::new(s.to_owned())) {
            linter.record_apex(&file, &mut project);
        }
        linter.resolve_apex(project);
        linter.set_visualforce_controllers(&self.controllers);
        if !self.schema.package_paths.is_empty() {
            linter.set_apex_schema(&self.schema.objects, &self.schema.dependencies);
        }
    }

    fn includes(&self, path: &Path) -> bool {
        if !path.starts_with(&self.root) {
            return false;
        }
        if crate::is_apex_path(path) {
            return self.needs_apex
                && (self.schema.package_paths.is_empty()
                    || self
                        .schema
                        .package_paths
                        .iter()
                        .any(|dir| path.starts_with(dir)));
        }
        self.needs_flows && path.to_str().is_some_and(crate::flow::is_flow_path)
    }
}

fn facts(linter: &Linter<'_>, text: String) -> Option<Project> {
    let file = ApexFile::new(text)?;
    let mut index = Project::default();
    linter.record_apex(&file, &mut index);
    Some(index)
}

impl Workspace {
    pub(crate) fn index_editor(&mut self, root: &Path) -> Result<()> {
        let root = std::path::absolute(root)?;
        let linter = self.linter();
        let needs_apex = linter.needs_all_apex();
        let needs_flows = linter.needs_all_flows();
        let metadata = linter
            .metadata
            .as_ref()
            .map(|scanner| crate::rules::metadata::Editor::new(&root, scanner, &self.config))
            .transpose()?
            .flatten();
        if !needs_apex && !needs_flows && metadata.is_none() {
            return Ok(());
        }
        // Only use packages declared by this workspace, never an ancestor's project.
        let mut roots = BTreeSet::new();
        if needs_apex && root.join("sfdx-project.json").is_file() {
            roots.insert(root.clone());
        }
        let mut schema = packages(BTreeSet::new(), roots, &self.config)?;
        let standalone = needs_apex && schema.package_paths.is_empty();
        let mut flows = HashMap::new();
        if standalone || needs_flows {
            for path in collect_matching(std::slice::from_ref(&root), &self.config, false, |p| {
                (standalone && crate::is_apex_path(p))
                    || (needs_flows && p.to_str().is_some_and(crate::flow::is_flow_path))
            })? {
                if crate::is_apex_path(&path) {
                    schema.sources.insert(path);
                } else if let Ok(text) = std::fs::read_to_string(&path) {
                    flows.insert(path, text);
                }
            }
        }
        let controllers = controllers(&linter, &schema.sources, |p| {
            std::fs::read_to_string(p).ok()
        })?;
        let apex: HashMap<_, _> = std::mem::take(&mut schema.sources)
            .into_par_iter()
            .filter(|p| crate::is_apex_path(p))
            .filter_map(|path| {
                let index = facts(&linter, std::fs::read_to_string(&path).ok()?)?;
                Some((path, index))
            })
            .collect();

        self.editor = Some(Box::new(EditorIndex {
            metadata,
            root,
            schema,
            controllers,
            apex,
            flows,
            resolved: Default::default(),
            needs_apex,
            needs_flows,
        }));
        Ok(())
    }

    pub(crate) fn indexed(&self, path: &Path) -> bool {
        self.editor
            .as_ref()
            .is_some_and(|index| index.includes(path))
            && !path.ancestors().any(|p| self.config.is_excluded(p))
    }

    /// None restores the saved version on close, or removes an unsaved source.
    pub(crate) fn update_index(&mut self, path: &Path, text: Option<&str>) -> bool {
        let Some(editor) = self.editor.as_mut() else {
            return false;
        };
        if path.ancestors().any(|p| self.config.is_excluded(p)) {
            return false;
        }
        let metadata_changed = editor
            .metadata
            .as_mut()
            .is_some_and(|metadata| metadata.update(path, text));
        if !editor.includes(path) {
            return metadata_changed;
        }
        let source = text
            .map(str::to_owned)
            .or_else(|| std::fs::read_to_string(path).ok());
        if crate::is_apex_path(path) {
            let updated = source.and_then(|s| facts(&self.linter(), s));
            let index = self.editor.as_mut().unwrap();
            if index.apex.get(path) == updated.as_ref() {
                return metadata_changed;
            }
            index.resolved.take();
            replace(&mut index.apex, path, updated);
        } else {
            let flows = &mut self.editor.as_mut().unwrap().flows;
            if flows.get(path) == source.as_ref() {
                return metadata_changed;
            }
            replace(flows, path, source);
        }
        true
    }

    /// Resolve one language at a time. Preview edits never modify the live snapshot.
    pub(crate) fn editor_linter(&self, path: &Path, preview: Option<&str>) -> Linter<'_> {
        let mut linter = self.linter();
        if let Some(metadata) = self
            .editor
            .as_ref()
            .and_then(|index| index.metadata.as_ref())
            && let Some(scanner) = &mut linter.metadata
        {
            metadata.attach(scanner, path);
        }
        if !self.indexed(path) {
            return linter;
        }
        let index = self.editor.as_ref().unwrap();
        if crate::is_apex_path(path) {
            if preview.is_none() {
                let resolved = index.resolved.get_or_init(|| {
                    index.resolve(&mut linter, path, None);
                    linter.project.take().unwrap().into_owned()
                });
                linter.project = Some(std::borrow::Cow::Borrowed(resolved));
            } else {
                index.resolve(&mut linter, path, preview);
            }
        } else {
            let flows: Vec<_> = index
                .flows
                .iter()
                .map(|(p, text)| {
                    let src = if p == path {
                        preview.unwrap_or(text)
                    } else {
                        text
                    };
                    (p.display().to_string(), src.to_owned())
                })
                .collect();
            linter.set_flows(&flows);
        }
        linter
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    #[test]
    fn previews_replace_only_the_selected_source_and_leave_the_cache_intact() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();
        let mut ws =
            Workspace::new(Config::parse("select=['AL417','AL701']", root).unwrap()).unwrap();
        let base = root.join("Base.cls");
        let client = root.join("Client.cls");
        let src = "class Client { Map<Key,String> values; }";
        let caller = root.join("AL701.flow-meta.xml");
        let callee = root.join("AL701_callee.flow-meta.xml");
        let flow = include_str!("../../tests/fixtures/rules/AL701.flow-meta.xml");
        let target = include_str!("../../tests/fixtures/rules/AL701_callee.flow-meta.xml");
        fs::write(&caller, flow).unwrap();
        fs::write(&callee, target).unwrap();
        fs::write(root.join("Key.cls"), "interface Key {}").unwrap();
        fs::write(
            &base,
            "abstract class Base implements Key { public Integer hashCode(){return 1;} }",
        )
        .unwrap();
        fs::write(root.join("Notes.txt"), "unrelated").unwrap();
        ws.index_editor(root).unwrap();
        assert!(!ws.indexed(&root.join("Notes.txt")));
        assert!(!ws.update_index(&callee, Some(target)));
        assert!(!ws.update_index(&base, None));
        let check = |path: &Path, preview: Option<&str>, other: &Path, text: &str| {
            ws.lint_buffer(&ws.editor_linter(path, preview), other, text)
                .len()
        };
        assert_eq!(check(&base, None, &client, src), 1);
        assert_eq!(check(&base, Some("class Base {}"), &client, src), 0);
        assert_eq!(check(&base, None, &client, src), 1);
        assert_eq!(check(&callee, None, &caller, flow), 1);
        assert_eq!(check(&callee, Some("<Flow/>"), &caller, flow), 0);
        assert_eq!(check(&callee, None, &caller, flow), 1);
    }

    #[test]
    fn only_selected_languages_and_packages_enter_the_index() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();
        fs::create_dir(root.join("src")).unwrap();
        fs::write(
            root.join("sfdx-project.json"),
            r#"{"packageDirectories":[{"path":"src"}],
            "plugins":{"dependencies":[{"namespace":"aa"}]}}"#,
        )
        .unwrap();
        fs::write(
            root.join("src/Controller.page"),
            r#"<apex:page controller="Main"/>"#,
        )
        .unwrap();
        fs::write(root.join("Outside.cls"), "class Outside {}").unwrap();
        fs::write(root.join("A.flow-meta.xml"), "<Flow/>").unwrap();
        let mut ws = Workspace::new(Config::parse("select=['AL310']", root).unwrap()).unwrap();
        ws.index_editor(root).unwrap();
        let service = root.join("src/Service.cls");
        assert!(ws.indexed(&service));
        assert!(!ws.indexed(&root.join("Outside.cls")));
        assert!(!ws.indexed(&root.join("A.flow-meta.xml")));
        let index = ws.editor.as_ref().unwrap();
        assert!(index.flows.is_empty());
        assert_eq!(index.controllers, ["Main"]);
        let src = "class Service { public static void run(){} public static void external(aa.Widget x){} }";
        ws.update_index(&service, Some(src));
        ws.update_index(
            &root.join("src/Caller.cls"),
            Some("class Caller { void run(){Service.run();} }"),
        );
        let linter = ws.editor_linter(&service, None);
        assert!(ws.lint_buffer(&linter, &service, src).is_empty());
        let mut flow = Workspace::new(Config::parse("select=['AL701']", root).unwrap()).unwrap();
        flow.index_editor(root).unwrap();
        assert!(!flow.indexed(&service));
        assert!(flow.editor.as_ref().unwrap().apex.is_empty());
    }

    #[test]
    fn metadata_boundaries_and_unsaved_field_targets() {
        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path();
        let project = r#"{"packageDirectories":[{"path":"src"}]}"#;
        fs::create_dir_all(root.join("src/nested/src")).unwrap();
        fs::write(root.join("sfdx-project.json"), project).unwrap();
        fs::write(root.join("src/nested/sfdx-project.json"), project).unwrap();
        let settings = "select=['metadata']\n[metadata]\ncomplete-custom-fields=true";
        let mut ws = Workspace::new(Config::parse(settings, root).unwrap()).unwrap();
        let caller = root.join("src/lwc/card/card.ts");
        let nested = root.join("src/nested/src/lwc/card/card.js");
        let src = "import region from '@salesforce/schema/Account.Region__c';";
        let count = |ws: &Workspace, path: &Path| {
            ws.lint_buffer(&ws.editor_linter(path, None), path, src)
                .len()
        };
        assert_eq!(count(&ws, &caller), 0);
        ws.index_editor(root).unwrap();
        assert_eq!(count(&ws, &caller), 1);
        assert_eq!(count(&ws, &nested), 0);
        assert!(!ws.update_index(&nested, Some(src)));
        assert!(!ws.update_index(&caller, Some(src)));
        let field = "objects/Account/fields/Region__c.field-meta.xml";
        assert!(!ws.update_index(&root.join("src/nested/src").join(field), Some("")));
        assert!(!ws.update_index(&root.join(field), Some("")));
        assert_eq!(count(&ws, &caller), 1);
        let target = root.join("src").join(field);
        assert!(ws.update_index(&target, Some("<CustomField/>")));
        assert_eq!(count(&ws, &caller), 0);
        assert!(ws.update_index(&target, None));
        assert_eq!(count(&ws, &caller), 1);
    }

    #[test]
    fn metadata_recovers_after_bad_relationship_xml_and_respects_exclusions() {
        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path();
        fs::create_dir_all(root.join("src")).unwrap();
        fs::write(
            root.join("sfdx-project.json"),
            r#"{"packageDirectories":[{"path":"src"}]}"#,
        )
        .unwrap();
        let mut ws=Workspace::new(Config::parse("select=['MD010']\nexclude=['src/ignored/**']\n[metadata]\ncomplete-custom-fields=true",root).unwrap()).unwrap();
        ws.index_editor(root).unwrap();
        let caller = root.join("src/lwc/card/card.js");
        let source = "import region from '@salesforce/schema/Contact.Customer__r.Region__c';";
        let count = |ws: &Workspace| {
            ws.lint_buffer(&ws.editor_linter(&caller, None), &caller, source)
                .len()
        };
        let lookup = root.join("src/objects/Contact/fields/Customer__c.field-meta.xml");
        let valid = "<CustomField><referenceTo>Account</referenceTo></CustomField>";
        ws.update_index(&lookup, Some(valid));
        assert_eq!(count(&ws), 1);
        ws.update_index(&lookup, Some("<CustomField>"));
        assert_eq!(count(&ws), 0);
        ws.update_index(&lookup, Some(valid));
        assert!(!ws.update_index(
            &root.join("src/ignored/Account/fields/Region__c.field-meta.xml"),
            Some("")
        ));
        assert_eq!(count(&ws), 1);
    }

    #[cfg(unix)]
    #[test]
    fn metadata_watcher_does_not_follow_a_replaced_target() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();
        fs::create_dir(root.join("src")).unwrap();
        fs::write(
            root.join("sfdx-project.json"),
            r#"{"packageDirectories":[{"path":"src"}]}"#,
        )
        .unwrap();
        let mut ws = Workspace::new(
            Config::parse(
                "select=['MD007']\n[metadata]\ncomplete-apex-classes=true",
                root,
            )
            .unwrap(),
        )
        .unwrap();
        let service = root.join("src/Service.cls");
        fs::write(&service, "class Service {}").unwrap();
        ws.index_editor(root).unwrap();
        fs::rename(&service, root.join("External.cls")).unwrap();
        std::os::unix::fs::symlink(root.join("External.cls"), &service).unwrap();
        ws.update_index(&service, None);
        let caller = root.join("src/lwc/card/card.js");
        assert!(
            ws.lint_buffer(
                &ws.editor_linter(&caller, None),
                &caller,
                "import f from '@salesforce/apex/Service.run';"
            )
            .is_empty()
        );
    }

    #[test]
    fn editor_removes_only_the_closed_duplicate() {
        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path();
        fs::create_dir_all(root.join("src")).unwrap();
        fs::write(
            root.join("sfdx-project.json"),
            r#"{"packageDirectories":[{"path":"src"}]}"#,
        )
        .unwrap();
        fs::write(root.join("src/A.cls"), "class A {}").unwrap();
        let mut ws = Workspace::new(
            Config::parse(
                "select=['MD007']\n[metadata]\ncomplete-apex-classes=true",
                root,
            )
            .unwrap(),
        )
        .unwrap();
        ws.index_editor(root).unwrap();
        let caller = root.join("src/lwc/card/card.js");
        let count = |ws: &Workspace| {
            ws.lint_buffer(
                &ws.editor_linter(&caller, None),
                &caller,
                "import f from '@salesforce/apex/A.run';",
            )
            .len()
        };
        let duplicate = root.join("src/extra/A.cls");
        assert_eq!(count(&ws), 1);
        ws.update_index(&duplicate, Some("class A {}"));
        assert_eq!(count(&ws), 0);
        ws.update_index(&duplicate, None);
        assert_eq!(count(&ws), 1);
    }
}
