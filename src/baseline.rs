//! Versioned finding snapshots. Paths are relative to the snapshot's directory.
use crate::diagnostic::Diagnostic;
use anyhow::{Context, Result, ensure};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::collections::{BTreeMap, HashMap};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::Mutex;

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct Snapshot {
    version: u32,
    files: BTreeMap<String, Vec<Entry>>,
}

#[derive(Clone, Deserialize, Serialize, PartialEq, Eq, PartialOrd, Ord, Hash)]
#[serde(deny_unknown_fields)]
struct Entry {
    rule: String,
    fingerprint: String,
}

impl Entry {
    fn new(d: &Diagnostic, lines: &[&str]) -> Self {
        let line = lines.get(d.line - 1).copied().unwrap_or_default();
        let mut hash = Sha256::new();
        hash.update((d.message.len() as u64).to_le_bytes());
        hash.update(&d.message);
        hash.update(line);
        Self {
            rule: d.code.to_string(),
            fingerprint: format!("{:x}", hash.finalize()),
        }
    }
}

enum Mode {
    Check(Snapshot),
    Generate(Mutex<Snapshot>),
}

pub(crate) struct Baseline {
    path: PathBuf,
    mode: Mode,
}

impl Baseline {
    pub(crate) fn open(path: &Path, generate: bool) -> Result<Self> {
        let path = std::path::absolute(path)?;
        let path = path
            .parent()
            .context("missing baseline directory")?
            .canonicalize()
            .with_context(|| format!("cannot resolve baseline directory for {}", path.display()))?
            .join(path.file_name().context("missing baseline file name")?);
        let load = || -> Result<Snapshot> {
            let bytes = std::fs::read(&path)?;
            let snapshot: Snapshot = serde_json::from_slice(&bytes)?;
            ensure!(
                snapshot.version == 1,
                "unsupported baseline version {}",
                snapshot.version
            );
            for entry in snapshot.files.values().flatten() {
                ensure!(
                    !entry.rule.is_empty()
                        && entry.fingerprint.len() == 64
                        && entry.fingerprint.bytes().all(|b| b.is_ascii_hexdigit()),
                    "invalid baseline entry"
                );
            }
            Ok(snapshot)
        };
        let mode = if generate {
            // Never overwrite an unrelated file passed as an output path.
            if path.try_exists()? {
                load().with_context(|| format!("refusing to overwrite {}", path.display()))?;
            }
            Mode::Generate(Mutex::new(Snapshot {
                version: 1,
                files: BTreeMap::new(),
            }))
        } else {
            Mode::Check(load().with_context(|| format!("cannot load baseline {}", path.display()))?)
        };
        Ok(Self { path, mode })
    }

    pub(crate) fn is_snapshot(&self, file: &Path) -> bool {
        file.canonicalize().is_ok_and(|p| p == self.path)
    }

    // Called once per source file after suppressions, using the exact text we linted.
    pub(crate) fn process(
        &self,
        file: &Path,
        src: &str,
        findings: &mut Vec<Diagnostic>,
    ) -> Result<()> {
        if findings.is_empty() {
            return Ok(());
        }
        let relative = pathdiff::diff_paths(
            file.canonicalize()?,
            self.path.parent().context("missing baseline directory")?,
        )
        .context("cannot resolve baseline path")?;
        let key = relative
            .to_str()
            .context("non-UTF-8 baseline path")?
            .replace(std::path::MAIN_SEPARATOR, "/");
        let lines: Vec<_> = src.lines().collect();
        match &self.mode {
            Mode::Generate(snapshot) => {
                let mut entries: Vec<_> = findings.iter().map(|d| Entry::new(d, &lines)).collect();
                entries.sort_unstable();
                snapshot.lock().unwrap().files.insert(key, entries);
            }
            Mode::Check(snapshot) => {
                if let Some(entries) = snapshot.files.get(&key) {
                    // Consume each match once so an additional identical line still fails CI.
                    let mut remaining = HashMap::new();
                    for entry in entries {
                        *remaining.entry(entry).or_insert(0usize) += 1;
                    }
                    findings.retain(|d| {
                        let entry = Entry::new(d, &lines);
                        let Some(count) = remaining.get_mut(&entry) else {
                            return true;
                        };
                        if *count == 0 {
                            return true;
                        }
                        *count -= 1;
                        false
                    });
                }
            }
        }
        Ok(())
    }

    pub(crate) fn finish(self) -> Result<()> {
        if let Mode::Generate(snapshot) = self.mode {
            let mut tmp = tempfile::NamedTempFile::new_in(
                self.path.parent().context("missing baseline directory")?,
            )?;
            let mut writer = std::io::BufWriter::new(tmp.as_file_mut());
            serde_json::to_writer_pretty(&mut writer, &snapshot.into_inner().unwrap())?;
            writeln!(writer)?;
            writer.flush()?;
            drop(writer);
            tmp.persist(&self.path)
                .with_context(|| format!("cannot write baseline {}", self.path.display()))?;
        }
        Ok(())
    }
}
