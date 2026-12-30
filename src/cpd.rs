//! Opt-in duplicate detection across Apex classes and triggers.
mod matching;

use crate::{config::Config, is_apex_path, manifest::Manifest};
use anyhow::{Context, Result};
use serde::Serialize;
use std::{
    collections::{HashMap, HashSet},
    num::NonZeroUsize,
    path::{Path, PathBuf},
};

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
    fn add(&mut self, file: usize, src: &str) {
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
        let mut suppressed = false;
        for token in TOKEN.find_iter(src) {
            let text = token.as_str();
            if text.starts_with("//") || text.starts_with("/*") {
                if text.contains("CPD-OFF") {
                    suppressed = true;
                } else if text.contains("CPD-ON") {
                    suppressed = false;
                }
                continue;
            }
            if suppressed {
                continue;
            }
            let id = self.tokens.len() + 1;
            self.tokens
                .push(*self.ids.entry(text.to_lowercase()).or_insert(id));
            self.spans.push(Span {
                file,
                start: position(token.start()),
                end: position(token.end()),
            });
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
    let mut files = crate::workspace::collect_matching(paths, config, true, is_apex_path)?;
    files.sort();
    let mut seen = HashSet::new();
    let mut corpus = Corpus::default();
    for (file, path) in files.iter().enumerate() {
        if !is_apex_path(path) || manifest.is_some_and(|m| !m.includes(path)) {
            continue;
        }
        if !seen.insert(path.canonicalize()?) {
            continue;
        }
        let src = std::fs::read_to_string(path)
            .with_context(|| format!("cannot read {}", path.display()))?;
        corpus.add(file, &src);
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
        corpus.add(0, "foo bar");
        corpus.add(1, "");
        corpus.add(2, "foo baz");
        let ids = &corpus.tokens;
        assert_eq!(ids.len(), 7);
        assert_eq!(ids[0], ids[4]);
        assert!(!ids.contains(&0));
        assert_eq!(ids.iter().collect::<HashSet<_>>().len(), 6);
        assert_eq!(matching::duplicates(ids, 1), vec![(1, vec![0, 4])]);
    }
}
