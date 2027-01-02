//! Opt-in CLI cache. Hash the bytes we actually lint, including out-of-scope
//! dependencies. A cache failure must never turn a failed scan into a clean one.
use super::*;
use crate::diagnostic::Severity;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::fs;
use std::io::Write;

const FILE: &str = ".aplint_cache/check-v1.cache";

#[derive(Default)]
pub(crate) struct Counts {
    pub hits: usize,
    pub partial: usize,
    pub misses: usize,
}

#[derive(Serialize, Deserialize)]
struct Snapshot {
    key: String,
    files: HashMap<String, Entry>,
}

#[derive(Serialize, Deserialize)]
struct Entry {
    dependencies: Option<Vec<crate::rules::metadata::Dependency>>,
    content: String,
    context: String,
    findings: Vec<(usize, usize, String, Severity, String)>,
}

fn hash(bytes: &[u8]) -> String {
    format!("{:x}", Sha256::digest(bytes))
}

impl Snapshot {
    fn load(key: &str) -> Option<Self> {
        let bytes = fs::read(FILE).ok()?;
        let mut parts = bytes.splitn(2, |b| *b == b'\n');
        let checksum = parts.next()?;
        let body = parts.next()?;
        if checksum != hash(body).as_bytes() {
            return None;
        }
        let snapshot: Self = serde_json::from_slice(body).ok()?;
        (snapshot.key == key).then_some(snapshot)
    }

    fn save(&self) -> Result<()> {
        let dir = Path::new(FILE).parent().unwrap();
        if !dir.exists() {
            fs::create_dir_all(dir)?;
            if let Ok(mut ignore) = fs::File::create_new(dir.join(".gitignore")) {
                ignore.write_all(b"*\n")?;
            }
        }
        anyhow::ensure!(!dir.is_symlink(), "cache directory is a symbolic link");
        let mut tmp = tempfile::NamedTempFile::new_in(dir)?;
        let bytes = serde_json::to_vec(self)?;
        writeln!(tmp, "{}", hash(&bytes))?;
        tmp.write_all(&bytes)?;
        tmp.persist(FILE)?;
        Ok(())
    }
}

struct Source {
    text: String,
    digest: String,
    binary: bool,
}

fn read(path: &Path) -> Result<Source> {
    let bytes = fs::read(path)?;
    let digest = hash(&bytes);
    // Broad text globs also select images and other binary resources.
    // Match lint_file's skip behavior without losing hits for the whole scan.
    let text = match String::from_utf8(bytes) {
        Ok(text) if !text.contains('\0') => Some(text),
        _ if !is_lintable(path) && !is_visualforce(path) => None,
        _ => anyhow::bail!("invalid source: {}", path.display()),
    };
    Ok(Source {
        binary: text.is_none(),
        text: text.unwrap_or_default(),
        digest,
    })
}

// Cross-file findings depend on the entire Apex index or the Flow folder.
// Use the same package discovery and effective schema inputs as a fresh scan.
struct Context {
    apex: String,
    flows: HashMap<PathBuf, String>,
}

impl Context {
    fn new(
        apex: Option<&ApexSources>,
        flows: &[PathBuf],
        sources: &HashMap<PathBuf, Source>,
    ) -> Result<Self> {
        let apex = if let Some(index) = apex {
            let inputs: Vec<_> = index
                .sources
                .iter()
                .map(|p| (p, &sources[p].digest))
                .collect();
            hash(&serde_json::to_vec(&(
                inputs,
                &index.package_paths,
                index.objects.iter().collect::<BTreeSet<_>>(),
                index.dependencies.iter().collect::<BTreeSet<_>>(),
            ))?)
        } else {
            String::new()
        };
        let mut folders = HashMap::<_, Vec<_>>::new();
        for path in flows {
            let source = &sources[&std::path::absolute(path)?];
            folders
                .entry(path.parent().unwrap().to_owned())
                .or_default()
                .push((path, &source.digest));
        }
        let mut keys = HashMap::new();
        for (dir, members) in folders {
            keys.insert(dir, hash(&serde_json::to_vec(&members)?));
        }
        Ok(Self { apex, flows: keys })
    }

    fn for_path(&self, path: &Path, shown: &str) -> &str {
        if crate::is_apex_path(path) {
            &self.apex
        } else if crate::flow::is_flow_path(shown) {
            self.flows
                .get(path.parent().unwrap())
                .map_or("", String::as_str)
        } else {
            ""
        }
    }
}

struct Input<'a> {
    path: &'a Path,
    shown: &'a str,
    source: &'a Source,
    context: &'a str,
    previous: Option<&'a Entry>,
}

impl Input<'_> {
    fn lint(
        &self,
        config: &Config,
        metadata: &HashMap<&str, &crate::rules::Meta>,
        parsed: &HashMap<PathBuf, ApexFile>,
        linter: &Linter<'_>,
        semantic: Option<&Linter<'_>>,
    ) -> Result<Vec<Diagnostic>> {
        if self.source.binary {
            return Ok(Vec::new());
        }
        let mut findings = Vec::new();
        if let Some(entry) = self.previous.filter(|_| self.hit() || self.partial()) {
            for (line, column, code, severity, message) in &entry.findings {
                if self.partial() && cross_apex(code) {
                    continue;
                }
                let (rule, category) = metadata.get(code.as_str()).map_or_else(
                    || {
                        let rule = config
                            .custom
                            .iter()
                            .find(|r| r.name == *code)
                            .ok_or_else(|| anyhow::anyhow!("unknown cached rule"))?;
                        Ok((code.clone().into(), rule.category()))
                    },
                    |m| Ok::<_, anyhow::Error>((m.name.into(), m.category.as_str())),
                )?;
                findings.push(Diagnostic {
                    path: self.shown.into(),
                    line: *line,
                    column: *column,
                    code: code.clone().into(),
                    rule,
                    category,
                    severity: *severity,
                    message: message.clone(),
                });
            }
        }
        if !self.hit() {
            let checker = if self.partial() {
                semantic.unwrap()
            } else {
                linter
            };
            let fresh = match parsed.get(&std::path::absolute(self.path)?) {
                Some(file) => checker.lint_parsed(self.shown, file),
                None => checker.lint(self.shown, &self.source.text),
            };
            findings.extend(fresh);
            if self.partial() {
                findings
                    .sort_by(|a, b| (a.line, a.column, &a.code).cmp(&(b.line, b.column, &b.code)));
            }
            let ignored = config.ignored_codes(self.path);
            findings.retain(|d| !ignored.contains(&d.code));
        }
        Ok(findings)
    }

    fn entry(&self, findings: &[Diagnostic], linter: &Linter) -> Entry {
        Entry {
            dependencies: if self.hit() {
                self.previous.unwrap().dependencies.clone()
            } else {
                linter
                    .metadata
                    .as_ref()
                    .and_then(|s| s.dependencies(self.path))
            },
            content: self.source.digest.clone(),
            context: self.context.to_owned(),
            findings: findings
                .iter()
                .map(|d| {
                    (
                        d.line,
                        d.column,
                        d.code.to_string(),
                        d.severity,
                        d.message.clone(),
                    )
                })
                .collect(),
        }
    }

    fn hit(&self) -> bool {
        self.previous.is_some_and(|old| old.context == self.context)
    }

    fn partial(&self) -> bool {
        self.previous.is_some() && !self.hit() && crate::is_apex_path(self.path)
    }
}

fn flow_dependencies(files: &[PathBuf], needs_flows: bool) -> Vec<PathBuf> {
    files
        .iter()
        .filter(|p| needs_flows && p.to_str().is_some_and(crate::flow::is_flow_path))
        .cloned()
        .collect()
}

// Only rebuild the semantic indexes touched by misses.
fn rebuild_targets<'a>(inputs: &[Input<'a>]) -> (bool, HashSet<&'a Path>) {
    let apex = inputs
        .iter()
        .any(|i| !i.hit() && crate::is_apex_path(i.path));
    let folders = inputs
        .iter()
        .filter(|i| !i.hit() && crate::flow::is_flow_path(i.shown))
        .filter_map(|i| i.path.parent())
        .collect();
    (apex, folders)
}

impl Workspace {
    pub(crate) fn lint_cached(
        &self,
        paths: &[PathBuf],
        baseline: Option<&Path>,
    ) -> Result<(WorkspaceResult, Counts)> {
        // Preserve the normal scan's handling of binary files, unreadable paths,
        // non-UTF-8 paths, invalid configuration and strict baseline errors.
        match self.try_cached(paths, baseline) {
            Ok(report) => Ok(report),
            Err(error) => {
                let mut result = match baseline {
                    Some(path) => self.lint_with_baseline(paths, path)?,
                    None => self.lint(paths)?,
                };
                result.warnings.push(format!("cache bypassed: {error}"));
                let counts = Counts {
                    misses: result.files_checked,
                    ..Counts::default()
                };
                Ok((result, counts))
            }
        }
    }

    fn cache_key(&self) -> Result<String> {
        Ok(hash(&serde_json::to_vec(&(
            env!("CARGO_PKG_VERSION"),
            std::env::current_dir()?,
            &self.config.root,
            &self.config.source_hash,
            self.rules.iter().map(|r| r.meta().code).collect::<Vec<_>>(),
            self.custom_rules()
                .iter()
                .map(|r| &r.name)
                .collect::<Vec<_>>(),
        ))?))
    }

    fn try_cached(
        &self,
        paths: &[PathBuf],
        baseline: Option<&Path>,
    ) -> Result<(WorkspaceResult, Counts)> {
        let baseline = baseline.map(|p| Baseline::open(p, false)).transpose()?;
        let mut linter = self.linter();
        let mut files = collect_matching(paths, &self.config, baseline.is_some(), |p| {
            is_lintable(p) || linter.checks_javascript(p) || linter.has_text_rules_for(p)
        })?;
        if let Some(snapshot) = &baseline {
            files.retain(|p| !snapshot.is_snapshot(p));
        }
        let apex = linter
            .needs_all_apex()
            .then(|| apex_sources(&files, self))
            .transpose()?;
        // Keep the full dependency set, but skip reading unrelated text files
        // outside the requested manifest.
        let needs_flows = linter.needs_all_flows();
        let flows = flow_dependencies(&files, needs_flows);
        let mut warnings = Vec::new();
        self.scope(&mut files, &mut warnings);
        if let Some(scanner) = &mut linter.metadata {
            scanner.prepare(&files, &self.config, true)?;
        }
        let mut paths: BTreeSet<_> = files
            .iter()
            .chain(&flows)
            .map(std::path::absolute)
            .collect::<io::Result<_>>()?;
        if let Some(index) = &apex {
            paths.extend(index.sources.iter().cloned());
        }
        let sources: HashMap<_, _> = paths
            .into_par_iter()
            .map(|p| read(&p).map(|source| (p, source)))
            .collect::<Result<_>>()?;
        let context = Context::new(apex.as_ref(), &flows, &sources)?;
        let key = self.cache_key()?;
        let old = Snapshot::load(&key);
        let mut inputs = Vec::new();
        for path in &files {
            let shown = path
                .to_str()
                .ok_or_else(|| anyhow::anyhow!("non-UTF-8 path"))?;
            let source = &sources[&std::path::absolute(path)?];
            let context = context.for_path(path, shown);
            let previous = old
                .as_ref()
                .and_then(|s| s.files.get(shown))
                // Targets can appear or disappear outside the scan and manifest.
                .filter(|e| e.content == source.digest)
                .filter(|e| {
                    linter
                        .metadata
                        .as_ref()
                        .is_none_or(|s| s.reusable(path, e.dependencies.as_deref()))
                });
            inputs.push(Input {
                path,
                shown,
                source,
                context,
                previous,
            });
        }
        let mut parsed = HashMap::new();
        let (needs_project, changed_folders) = rebuild_targets(&inputs);
        if let Some(index) = apex
            && needs_project
        {
            parsed = prepare_apex(&mut linter, index, |p| Some(sources[p].text.clone()))?;
        }
        if !changed_folders.is_empty() {
            linter.set_flows(
                &flows
                    .into_iter()
                    .filter(|p| changed_folders.contains(p.parent().unwrap()))
                    .map(|p| {
                        Ok((
                            p.display().to_string(),
                            sources[&std::path::absolute(p)?].text.clone(),
                        ))
                    })
                    .collect::<Result<Vec<_>>>()?,
            );
        }
        // On a project edit, reuse all local diagnostics in unchanged classes.
        let semantic = inputs.iter().any(Input::partial).then(|| {
            let rules = self
                .rules
                .iter()
                .copied()
                .filter(|r| cross_apex(r.meta().code))
                .collect();
            let mut subset = Linter::with_options(rules, self.config.options.clone());
            subset.project = linter.project.as_deref().map(std::borrow::Cow::Borrowed);
            subset
        });
        let metadata: HashMap<_, _> = self
            .rules
            .iter()
            .map(|r| (r.meta().code, r.meta()))
            .collect();
        let results: Vec<_> = inputs
            .par_iter()
            .map(|i| i.lint(&self.config, &metadata, &parsed, &linter, semantic.as_ref()))
            .collect::<Result<_>>()?;
        let mut counts = Counts::default();
        for i in &inputs {
            if i.hit() {
                counts.hits += 1;
            } else if i.partial() {
                counts.partial += 1;
            } else {
                counts.misses += 1;
            }
        }
        if counts.hits != inputs.len() {
            let files = inputs
                .iter()
                .zip(&results)
                .map(|(i, findings)| (i.shown.to_owned(), i.entry(findings, &linter)))
                .collect();
            if let Err(error) = (Snapshot { key, files }).save() {
                warnings.push(format!("could not write {FILE}: {error}"));
            }
        }
        let mut diagnostics = Vec::new();
        for (i, mut findings) in inputs.iter().zip(results) {
            if let Some(snapshot) = &baseline {
                snapshot.process(i.path, &i.source.text, &mut findings)?;
            }
            diagnostics.append(&mut findings);
        }
        diagnostics.sort_by(|a, b| (&a.path, a.line, a.column).cmp(&(&b.path, b.line, b.column)));
        Ok((
            WorkspaceResult {
                diagnostics,
                files_checked: files.len(),
                warnings,
            },
            counts,
        ))
    }
}

fn cross_apex(code: &str) -> bool {
    matches!(code, "AL310" | "AL417" | "GE001" | "GE002" | "GE003")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_cross_flow_rules_need_flow_dependencies() {
        let files = [PathBuf::from("A.cls"), PathBuf::from("B.flow-meta.xml")];
        assert!(flow_dependencies(&files, false).is_empty());
        assert_eq!(flow_dependencies(&files, true), files[1..]);
    }

    #[test]
    fn cache_misses_rebuild_only_the_affected_indexes() {
        let source = Source {
            text: String::new(),
            digest: String::new(),
            binary: false,
        };
        let entry = Entry {
            dependencies: None,
            content: String::new(),
            context: String::new(),
            findings: vec![],
        };
        let input = |shown: &'static str, hit: bool| Input {
            path: Path::new(shown),
            shown,
            source: &source,
            context: "",
            previous: hit.then_some(&entry),
        };
        let mixed = [
            input("classes/A.cls", true),
            input("stable/B.flow-meta.xml", true),
            input("changed/C.flow-meta.xml", false),
            input("other/D.txt", false),
        ];
        assert_eq!(
            rebuild_targets(&mixed),
            (false, HashSet::from([Path::new("changed")]))
        );
        assert_eq!(
            rebuild_targets(&[input("classes/A.cls", false)]),
            (true, HashSet::new())
        );
    }
}
