//! Opt-in duplicate detection within one language at a time.
mod html;
mod matching;
mod script;
mod visualforce;
mod xml;

use crate::{config::Config, is_apex_path, manifest::Manifest};
use anyhow::{Context, Result};
use clap::ValueEnum;
use serde::Serialize;
use std::{
    collections::{BTreeMap, HashMap, HashSet},
    num::NonZeroUsize,
    path::{Path, PathBuf},
};

/// Source language and file extensions for one duplicate scan.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, ValueEnum, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Language {
    Apex,
    #[value(alias = "js")]
    Javascript,
    #[value(alias = "ts")]
    Typescript,
    Html,
    Visualforce,
    Xml,
}

impl Language {
    fn includes(self, path: &Path) -> bool {
        let ext = path.extension().and_then(|s| s.to_str());
        match self {
            Self::Apex => is_apex_path(path),
            Self::Javascript => matches!(ext, Some("js" | "mjs" | "cjs")),
            Self::Typescript => ext == Some("ts"),
            Self::Xml => ext == Some("xml"),
            Self::Visualforce => crate::workspace::is_visualforce(path),
            Self::Html => matches!(
                ext,
                Some("html" | "htm" | "xhtml" | "xht" | "shtml" | "cmp")
            ),
        }
    }
}

/// A duplicate group from a scan of all supported languages.
#[derive(Debug, Serialize)]
pub struct LanguageDuplicate {
    pub language: Language,
    #[serde(flatten)]
    pub group: Duplicate,
}

/// One repeated block and its non-overlapping occurrences in source order.
#[derive(Debug, Serialize)]
pub struct Duplicate {
    pub tokens: usize,
    pub locations: Vec<Location>,
}

/// One-based Unicode coordinates. The end is exclusive.
#[derive(Debug, Serialize)]
pub struct Location {
    pub path: PathBuf,
    pub start_line: usize,
    pub start_column: usize,
    pub end_line: usize,
    pub end_column: usize,
}

#[derive(Clone, Copy, Default)]
struct Span {
    file: usize,
    start: (usize, usize),
    end: (usize, usize),
}

#[derive(Default)]
struct Corpus {
    ids: HashMap<String, usize>,
    tokens: Vec<usize>,
    spans: Vec<Span>,
}

impl Corpus {
    fn add(&mut self, file: usize, src: &str, language: Language) {
        // Apex CPD operates on lexical tokens, including in incomplete fragments.
        // Comparisons like >= are two tokens, but compound assignments are one.
        static TOKEN: std::sync::LazyLock<regex::Regex> = std::sync::LazyLock::new(|| {
            regex::Regex::new(
                r"(?x)
                //[^\r\n]* | (?s:/\*.*?\*/) | '(?:\\.|[^'\\])*'
                | (?i:system\.runas)\b | [\p{L}_$][\p{L}\p{N}_$]*
                | [0-9]*\.[0-9]+[dD]? | [0-9]+[lL]?
                | >>>= | >>= | <<= | === | !== | == | != | => | <> | \+\+ | --
                | && | \|\| | \?\. | \?\? | [-+*/&|^]= | \S
            ",
            )
            .expect("valid Apex token pattern")
        });
        let (mut byte, mut line, mut column) = (0, 1, 1);
        let mut position = |offset| {
            for ch in src[byte..offset].chars() {
                if ch == '\n' {
                    line += 1;
                    column = 1;
                } else {
                    column += 1;
                }
            }
            byte = offset;
            (line, column)
        };
        let mut push = |range: std::ops::Range<usize>, image: String| {
            let id = self.tokens.len() + 1;
            self.tokens.push(*self.ids.entry(image).or_insert(id));
            self.spans.push(Span {
                file,
                start: position(range.start),
                end: position(range.end),
            });
        };
        let mut suppressed = false;
        let mut emit = |token: regex::Match, comment: bool| {
            let text = token.as_str();
            if comment {
                if text.contains("CPD-OFF") {
                    suppressed = true;
                } else if text.contains("CPD-ON") {
                    suppressed = false;
                }
                return;
            }
            if suppressed {
                return;
            }
            let image = match language {
                Language::Apex => text.to_lowercase(),
                _ => text.to_owned(),
            };
            push(token.range(), image);
        };
        match language {
            Language::Apex => {
                for token in TOKEN.find_iter(src) {
                    let text = token.as_str();
                    emit(token, text.starts_with("//") || text.starts_with("/*"));
                }
            }
            Language::Xml => xml::tokenize(src, push),
            Language::Visualforce => visualforce::tokenize(src, push),
            Language::Html => html::tokenize(src, push),
            _ => script::tokenize(src, language, emit),
        }
        // No interned image can use this ID. Matches cannot cross files.
        self.tokens.push(self.tokens.len() + 1);
        self.spans.push(Span::default());
    }
}

/// Scan selected Apex files without running the ordinary lint rules.
pub fn apex(
    paths: &[impl AsRef<Path>],
    config: &Config,
    manifest: Option<&Manifest>,
    minimum_tokens: NonZeroUsize,
) -> Result<Vec<Duplicate>> {
    scan(paths, config, manifest, minimum_tokens, Language::Apex)
}

/// Find duplicate blocks in one language, including files outside Lightning bundles.
pub fn scan(
    paths: &[impl AsRef<Path>],
    config: &Config,
    manifest: Option<&Manifest>,
    minimum_tokens: NonZeroUsize,
    language: Language,
) -> Result<Vec<Duplicate>> {
    let mut files =
        crate::workspace::collect_matching(paths, config, true, |p| language.includes(p))?;
    // Explicit file arguments bypass the directory walker's predicate.
    files.retain(|p| language.includes(p));
    scan_files(files, manifest, minimum_tokens, language)
}

/// Walk the workspace once and compare files only within each language.
/// Each language's token corpus is released before the next is built.
pub fn scan_all(
    paths: &[impl AsRef<Path>],
    config: &Config,
    manifest: Option<&Manifest>,
    minimum_tokens: NonZeroUsize,
) -> Result<Vec<LanguageDuplicate>> {
    let classify = |path: &Path| {
        Language::value_variants()
            .iter()
            .copied()
            .find(|lang| lang.includes(path))
    };
    let files = crate::workspace::collect_matching(paths, config, true, |p| classify(p).is_some())?;
    let mut batches = BTreeMap::<Language, Vec<PathBuf>>::new();
    for path in files {
        if let Some(language) = classify(&path) {
            batches.entry(language).or_default().push(path);
        }
    }
    let mut result = Vec::new();
    for (language, files) in batches {
        let groups = scan_files(files, manifest, minimum_tokens, language)?;
        result.extend(
            groups
                .into_iter()
                .map(|group| LanguageDuplicate { language, group }),
        );
    }
    result.sort_by(|a, b| {
        let first = |site: &Location| (site.start_line, site.start_column);
        let left = &a.group.locations[0];
        let right = &b.group.locations[0];
        b.group
            .tokens
            .cmp(&a.group.tokens)
            .then_with(|| left.path.cmp(&right.path))
            .then_with(|| first(left).cmp(&first(right)))
    });
    Ok(result)
}

fn scan_files(
    mut files: Vec<PathBuf>,
    manifest: Option<&Manifest>,
    minimum_tokens: NonZeroUsize,
    language: Language,
) -> Result<Vec<Duplicate>> {
    files.sort();
    let mut seen = HashSet::new();
    let mut corpus = Corpus::default();
    for (file, path) in files.iter().enumerate() {
        if manifest.is_some_and(|m| !m.includes_cpd(path)) {
            continue;
        }
        if !seen.insert(path.canonicalize()?) {
            continue;
        }
        let src = std::fs::read_to_string(path)
            .with_context(|| format!("cannot read {}", path.display()))?;
        corpus.add(file, &src, language);
    }
    drop(corpus.ids);
    Ok(matching::duplicates(&corpus.tokens, minimum_tokens.get())
        .into_iter()
        .map(|(tokens, sites)| {
            let locations = sites
                .into_iter()
                .map(|i| {
                    let first = corpus.spans[i];
                    let last = corpus.spans[i + tokens - 1];
                    Location {
                        path: files[first.file].clone(),
                        start_line: first.start.0,
                        start_column: first.start.1,
                        end_line: last.end.0,
                        end_column: last.end.1,
                    }
                })
                .collect();
            Duplicate { tokens, locations }
        })
        .collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn file_boundaries_are_unique_even_around_empty_files() {
        let mut corpus = Corpus::default();
        corpus.add(0, "foo bar", Language::Apex);
        corpus.add(1, "", Language::Apex);
        corpus.add(2, "foo baz", Language::Apex);
        let ids = &corpus.tokens;
        assert_eq!(ids.len(), 7);
        assert_eq!(ids[0], ids[4]);
        assert!(!ids.contains(&0));
        assert_eq!(ids.iter().collect::<HashSet<_>>().len(), 6);
        assert_eq!(matching::duplicates(ids, 1), vec![(1, vec![0, 4])]);
    }
}
