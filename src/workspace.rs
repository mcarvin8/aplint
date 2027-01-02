//! Filesystem linting shared by the CLI and library callers.

use crate::metadata::{Project, object_name, project_root};
mod cache;
mod editor;
use crate::baseline::Baseline;
use crate::fix::FileFix;
use crate::{
    ApexFile, Linter, config::Config, diagnostic::Diagnostic, manifest::Manifest, rules::Rule,
};
use anyhow::Result;
use editor::EditorIndex;
use rayon::prelude::*;
use std::collections::{BTreeSet, HashMap, HashSet};
use std::io;
use std::path::{Path, PathBuf};
use std::sync::Mutex;

/// A reusable configuration and rule selection for filesystem scans.
///
/// ```no_run
/// use aplint::{Workspace, config::Config};
/// use std::path::Path;
///
/// let config = Config::discover(Path::new("."))?;
/// let workspace = Workspace::new(config)?;
/// let report = workspace.lint(&["force-app"])?;
/// for finding in report.diagnostics {
///     println!("{}:{} {}", finding.path, finding.line, finding.message);
/// }
/// # Ok::<(), anyhow::Error>(())
/// ```
pub struct Workspace {
    config: Config,
    rules: Vec<&'static dyn Rule>,
    inactive_metadata: bool,
    manifest: Option<Manifest>,
    editor: Option<Box<EditorIndex>>,
}

/// Findings and nonfatal warnings from a workspace scan.
#[derive(Debug, serde::Serialize)]
pub struct WorkspaceResult {
    /// Sorted by path, line and column.
    pub diagnostics: Vec<Diagnostic>,
    /// Files selected after exclusions and manifest filtering, including skipped reads.
    pub files_checked: usize,
    /// Manifest notices and unreadable files, without a CLI prefix.
    pub warnings: Vec<String>,
}

impl Workspace {
    /// Use the configured rules. Use [`Config::new`] to skip config discovery.
    pub fn new(config: Config) -> Result<Self> {
        Self::with_selectors(config, &[], &[])
    }

    /// Apply the same selection overrides as [`Config::selected_rules`].
    pub fn with_selectors(
        mut config: Config,
        select: &[String],
        ignore: &[String],
    ) -> Result<Self> {
        let (rules, inactive_metadata) = config.scan_rules(select, ignore)?;
        config.select_custom(select, ignore);
        Ok(Self {
            config,
            rules,
            inactive_metadata,
            manifest: None,
            editor: None,
        })
    }

    /// Restrict findings to the union of the given package manifests.
    /// Paths are relative to the working directory. Manifests are read once
    /// here. Passing an empty slice clears the restriction.
    pub fn with_manifests(mut self, paths: &[impl AsRef<Path>]) -> Result<Self> {
        self.manifest = (!paths.is_empty())
            .then(|| Manifest::load(paths))
            .transpose()?;
        Ok(self)
    }

    /// Selected custom rules in configuration order.
    pub fn custom_rules(&self) -> &[crate::config::CustomRule] {
        &self.config.custom
    }

    /// Build a source linter with the selected built-in and custom rules.
    pub fn linter(&self) -> Linter<'_> {
        let mut linter = Linter::with_options(self.rules.clone(), self.config.options.clone());
        linter.metadata = crate::rules::metadata::Scanner::new(&self.rules);
        if !self.custom_rules().is_empty() {
            linter.custom = Some(&self.config);
            linter.xpath = self
                .custom_rules()
                .iter()
                .filter_map(|rule| match &rule.matcher {
                    crate::config::Matcher::XPath(query) => Some((rule, query)),
                    _ => None,
                })
                .collect();
        }
        linter
    }

    /// Check the current editor buffer without consulting the on-disk source.
    pub(crate) fn lint_buffer(
        &self,
        linter: &Linter<'_>,
        path: &Path,
        text: &str,
    ) -> Vec<Diagnostic> {
        if path.ancestors().any(|p| self.config.is_excluded(p)) {
            return Vec::new();
        }
        let ignored = self.config.ignored_codes(path);
        let mut diagnostics = linter.lint(&path.to_string_lossy(), text);
        diagnostics.retain(|d| !ignored.contains(&d.code));
        diagnostics
    }

    /// Validate an editor edit against every active rule, even for a single quick fix.
    pub(crate) fn fix_buffer(
        &self,
        path: &Path,
        text: &str,
        selected: &[Diagnostic],
        before: &[Diagnostic],
    ) -> Option<FileFix> {
        let plan = FileFix::plan(
            path,
            text,
            selected,
            self.config.options.no_mixed_indentation,
        )?;
        let linter = self.editor_linter(path, Some(plan.updated()));
        let after = self.lint_buffer(&linter, path, plan.updated());
        plan.improves(before, &after).then_some(plan)
    }

    /// Selected built-in rules in code order, suitable for [`crate::sarif::to_sarif`].
    pub fn rules(&self) -> &[&'static dyn Rule] {
        &self.rules
    }

    /// Scan files or directories, rebuilding project and subflow indexes on each call.
    /// Relative inputs use the process working directory. Config patterns use the config root.
    /// The report contains findings and read warnings. Invalid Salesforce project
    /// metadata encountered while building the Apex index returns an error.
    pub fn lint(&self, paths: &[impl AsRef<Path>]) -> Result<WorkspaceResult> {
        self.scan(paths, None, None)
    }

    /// Return only findings not accounted for by the given JSON baseline.
    pub fn lint_with_baseline(
        &self,
        paths: &[impl AsRef<Path>],
        baseline: &Path,
    ) -> Result<WorkspaceResult> {
        self.scan(paths, Some(Baseline::open(baseline, false)?), None)
    }

    /// Write the current findings as a baseline and return the full scan.
    pub fn generate_baseline(
        &self,
        paths: &[impl AsRef<Path>],
        baseline: &Path,
    ) -> Result<WorkspaceResult> {
        self.scan(paths, Some(Baseline::open(baseline, true)?), None)
    }

    /// Plan safe edits after applying the same filters as a workspace scan.
    /// The report describes the original sources. No files are written.
    pub fn plan_fixes(
        &self,
        paths: &[impl AsRef<Path>],
        baseline: Option<&Path>,
    ) -> Result<(WorkspaceResult, Vec<FileFix>)> {
        let fixes = Mutex::new(Vec::new());
        let baseline = baseline
            .map(|path| Baseline::open(path, false))
            .transpose()?;
        let report = self.scan(paths, baseline, Some(&fixes))?;
        let mut fixes = fixes.into_inner().unwrap();
        fixes.sort_by(|a, b| a.path().cmp(b.path()));
        Ok((report, fixes))
    }

    fn scope(&self, files: &mut Vec<PathBuf>, warnings: &mut Vec<String>) {
        if self
            .rules
            .iter()
            .any(|r| r.meta().category == crate::rules::Category::Graph)
        {
            warnings.push("Graph preview checks indexed Apex only. Missing sources, ambiguous methods and unresolved dispatch can affect results.".to_owned());
        }
        if self.inactive_metadata && self.custom_rules().is_empty() {
            warnings.push("no metadata checks enabled. Set the corresponding complete-* options in [metadata] in aplint.toml only for complete local inventories".to_owned());
        }
        if let Some(m) = &self.manifest {
            files.retain(|f| m.includes(f));
            if m.is_empty() {
                warnings.push("the manifest lists no Apex classes, triggers or flows, Lightning bundles, permission sets or profiles".to_owned());
            }
            for member in m.missing(files) {
                warnings.push(format!(
                    "warning: {member} is in the manifest but has no file under the given paths"
                ));
            }
        }
    }

    fn scan(
        &self,
        paths: &[impl AsRef<Path>],
        baseline: Option<Baseline>,
        fixes: Option<&Mutex<Vec<FileFix>>>,
    ) -> Result<WorkspaceResult> {
        let config = &self.config;
        let mut linter = self.linter();
        let mut warnings = Vec::new();
        let mut files =
            collect_matching(paths, config, baseline.is_some() || fixes.is_some(), |p| {
                is_lintable(p) || linter.checks_javascript(p) || linter.has_text_rules_for(p)
            })?;
        if fixes.is_some() {
            let mut seen = HashSet::new();
            files.retain(|p| seen.insert(std::path::absolute(p).unwrap_or_else(|_| p.clone())));
        }
        if let Some(snapshot) = &baseline {
            files.retain(|p| !snapshot.is_snapshot(p));
        }
        let parsed = if linter.needs_all_apex() {
            prepare_apex(&mut linter, apex_sources(&files, self)?, |p| {
                std::fs::read_to_string(p).ok()
            })?
        } else {
            HashMap::new()
        };
        if linter.needs_all_flows() {
            prepare_flows(&mut linter, &files);
        }
        self.scope(&mut files, &mut warnings);
        if let Some(scanner) = &mut linter.metadata {
            scanner.prepare(&files, config, false)?;
        }
        let read_errors = std::sync::Mutex::new(Vec::new());
        let mut diags: Vec<Diagnostic> = files
            .par_iter()
            .flat_map_iter(|p| {
                match lint_file(&linter, &parsed, p, config, baseline.as_ref(), fixes) {
                    Ok(diags) => diags,
                    Err(err) => {
                        read_errors
                            .lock()
                            .unwrap()
                            .push(format!("cannot read {}: {err}", p.display()));
                        vec![]
                    }
                }
            })
            .collect();
        diags.sort_by(|a, b| (&a.path, a.line, a.column).cmp(&(&b.path, b.line, b.column)));
        let mut errors = read_errors.into_inner().unwrap();
        if (baseline.is_some() || fixes.is_some())
            && let Some(error) = errors.first()
        {
            anyhow::bail!("{error}");
        }
        if let Some(snapshot) = baseline {
            snapshot.finish()?;
        }
        errors.sort();
        warnings.extend(errors);
        Ok(WorkspaceResult {
            diagnostics: diags,
            files_checked: files.len(),
            warnings,
        })
    }
}

/// Reuse the parse trees built for project-wide resolution when linting individual files.
fn prepare_apex(
    linter: &mut Linter<'_>,
    input: ApexSources,
    read: impl Fn(&Path) -> Option<String> + Sync,
) -> Result<HashMap<PathBuf, ApexFile>> {
    let ApexSources {
        mut sources,
        objects,
        dependencies,
        package_paths,
    } = input;
    let controllers = controllers(linter, &sources, &read)?;
    sources.retain(|p| !is_visualforce(p));
    let parsed: HashMap<_, _> = sources
        .into_par_iter()
        .filter_map(|p| {
            let file = ApexFile::new(read(&p)?)?;
            Some((p, file))
        })
        .collect();
    linter.set_parsed_apex(parsed.par_iter().map(|(_, file)| file));
    linter.set_visualforce_controllers(&controllers);
    if !package_paths.is_empty() {
        linter.set_apex_schema(&objects, &dependencies);
    }

    Ok(parsed)
}

fn controllers(
    linter: &Linter<'_>,
    sources: &BTreeSet<PathBuf>,
    read: impl Fn(&Path) -> Option<String>,
) -> Result<Vec<String>> {
    let mut controllers = Vec::new();
    if linter.rules().iter().any(|r| r.meta().code == "AL310") {
        let attributes =
            regex::Regex::new(r#"(?i)\b(?:controller|extensions)\s*=\s*["']([^"']+)["']"#)?;
        for path in sources.iter().filter(|p| is_visualforce(p)) {
            if let Some(text) = read(path) {
                for caps in attributes.captures_iter(&text) {
                    controllers.extend(caps[1].split(',').map(|s| s.trim().to_owned()));
                }
            }
        }
    }
    Ok(controllers)
}

fn prepare_flows(linter: &mut Linter<'_>, files: &[PathBuf]) {
    // Before the manifest filter: subflows it leaves out are still called.
    let flows: Vec<(String, String)> = files
        .par_iter()
        .filter(|p| p.to_str().is_some_and(crate::flow::is_flow_path))
        .filter_map(|p| {
            let src = std::fs::read_to_string(p).ok()?;
            Some((p.display().to_string(), src))
        })
        .collect();
    linter.set_flows(&flows);
}

fn lint_file(
    linter: &Linter<'_>,
    parsed: &HashMap<PathBuf, ApexFile>,
    p: &Path,
    config: &Config,
    baseline: Option<&Baseline>,
    fixes: Option<&Mutex<Vec<FileFix>>>,
) -> Result<Vec<Diagnostic>> {
    let shown = p.display().to_string();
    let owned;
    let (src, mut diags) = if let Some(file) = std::path::absolute(p)
        .ok()
        .and_then(|path| parsed.get(&path))
    {
        (file.src.as_str(), linter.lint_parsed(&shown, file))
    } else {
        match std::fs::read_to_string(p) {
            Ok(src) if src.contains('\0') => return Ok(vec![]),
            Ok(src) => {
                owned = src;
                (owned.as_str(), linter.lint(&shown, &owned))
            }
            Err(e) if !is_lintable(p) && e.kind() == io::ErrorKind::InvalidData => {
                return Ok(vec![]);
            }
            Err(e) => return Err(e.into()),
        }
    };
    let ignored = config.ignored_codes(p);
    let filter = |text: &str, findings: &mut Vec<Diagnostic>| -> Result<()> {
        if !ignored.is_empty() {
            findings.retain(|d| !ignored.contains(&d.code));
        }
        if let Some(snapshot) = baseline {
            snapshot.process(p, text, findings)?;
        }
        Ok(())
    };
    filter(src, &mut diags)?;
    if let Some(plans) = fixes
        && let Some(plan) = FileFix::plan(p, src, &diags, config.options.no_mixed_indentation)
    {
        let mut after = linter.lint(&shown, plan.updated());
        filter(plan.updated(), &mut after)?;
        if plan.improves(&diags, &after) {
            plans.lock().unwrap().push(plan);
        }
    }
    Ok(diags)
}

/// True for Apex classes and triggers, and flows.
fn is_lintable(p: &Path) -> bool {
    crate::is_apex_path(p) || p.to_str().is_some_and(crate::flow::is_flow_path)
}

pub(crate) fn is_visualforce(p: &Path) -> bool {
    matches!(
        p.extension().and_then(|s| s.to_str()),
        Some("page" | "component")
    )
}

pub(crate) fn collect_matching(
    paths: &[impl AsRef<Path>],
    config: &Config,
    strict: bool,
    include: impl Fn(&Path) -> bool,
) -> Result<Vec<PathBuf>> {
    let mut out = Vec::new();
    for root in paths {
        let root = root.as_ref();
        if root.is_file() {
            if !config.is_excluded(root) {
                out.push(root.to_path_buf());
            }
            continue;
        }
        let cfg = config.clone();
        // Respects .gitignore / .ignore, like ruff and ripgrep.
        let walker = ignore::WalkBuilder::new(root)
            .filter_entry(move |e| !cfg.is_excluded(e.path()))
            .build();
        for entry in walker {
            let entry = match entry {
                Ok(entry) => entry,
                Err(err) if strict => return Err(err.into()),
                Err(_) => continue,
            };
            let p = entry.path();
            if entry.file_type().is_some_and(|t| t.is_file()) && include(p) {
                out.push(p.to_path_buf());
            }
        }
    }
    Ok(out)
}

struct ApexSources {
    sources: BTreeSet<PathBuf>,
    objects: HashSet<String>,
    dependencies: HashSet<String>,
    package_paths: Vec<PathBuf>,
}

// Keep diagnostic paths separate from the Salesforce package index.
fn apex_sources(files: &[PathBuf], workspace: &Workspace) -> Result<ApexSources> {
    let apex: BTreeSet<_> = files
        .iter()
        .filter(|p| crate::is_apex_path(p))
        .filter_map(|p| std::path::absolute(p).ok())
        .collect();
    let dirs: BTreeSet<_> = apex.iter().filter_map(|p| p.parent()).collect();
    let roots: BTreeSet<_> = dirs.iter().filter_map(|p| project_root(p)).collect();
    packages(apex, roots, workspace)
}

fn packages(
    mut apex: BTreeSet<PathBuf>,
    roots: BTreeSet<PathBuf>,
    workspace: &Workspace,
) -> Result<ApexSources> {
    let config = &workspace.config;
    let mut objects = HashSet::new();
    let mut dependencies = HashSet::new();
    let mut package_paths = Vec::new();
    for root in roots {
        let project = Project::read(&root)?;
        if project.incomplete && workspace.rules.iter().any(|r| r.meta().code == "GE001") {
            anyhow::bail!(
                "GE001 requires all package directories in {} to be available",
                root.display()
            );
        }
        dependencies.extend(project.dependencies);
        let paths = project.paths;
        if paths.is_empty() {
            continue;
        }
        package_paths.extend(paths.iter().cloned());
        apex.retain(|p| {
            !p.starts_with(&root) || paths.iter().any(|package| p.starts_with(package))
        });
        for path in paths {
            for p in collect_matching(&[path], config, false, |p| {
                object_name(p).is_some()
                    || is_visualforce(p)
                    || (is_lintable(p) && !p.to_str().is_some_and(crate::flow::is_flow_path))
            })? {
                if let Some(name) = object_name(&p) {
                    let name = name.to_ascii_lowercase();
                    if let Some(ns) = project.namespace.as_deref() {
                        objects.insert(format!("{}__{}", ns, name));
                    }
                    objects.insert(name);
                } else {
                    apex.insert(p);
                }
            }
        }
    }
    Ok(ApexSources {
        sources: apex,
        objects,
        dependencies,
        package_paths,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    #[test]
    fn apex_index_respects_package_boundaries_and_object_namespace() {
        let dir = std::env::temp_dir().join(format!("aplint-index-{}", std::process::id()));
        let project = dir.join("project");
        let package = project.join("src");
        fs::create_dir_all(&package).unwrap();
        fs::write(
            project.join("sfdx-project.json"),
            r#"{"namespace":"Acme","packageDirectories":[{"path":"src"}]}"#,
        )
        .unwrap();
        let standalone = dir.join("Standalone.cls");
        let outside_package = project.join("Example.cls");
        let service = package.join("Service.cls");
        for path in [&standalone, &outside_package, &service] {
            fs::write(path, "").unwrap();
        }
        fs::write(package.join("Update.flow-meta.xml"), "<Flow/>").unwrap();
        fs::write(package.join("notes.txt"), "not Apex").unwrap();
        fs::write(
            package.join("Invoice__c.object-meta.xml"),
            "<CustomObject/>",
        )
        .unwrap();

        // Only the project's own inputs are restricted to its declared packages.
        let index = apex_sources(
            &[standalone.clone(), outside_package],
            &super::Workspace::new(Config::new(&dir)).unwrap(),
        )
        .unwrap();
        fs::remove_dir_all(&dir).unwrap();
        assert_eq!(index.sources, BTreeSet::from([standalone, service]));
        assert_eq!(
            index.objects,
            HashSet::from(["invoice__c".to_owned(), "acme__invoice__c".to_owned()])
        );
    }
}
