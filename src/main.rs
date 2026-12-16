use anyhow::{Result, bail};
use aplint::{
    Linter, config::Config, diagnostic::Diagnostic, diagnostic::Severity, manifest::Manifest, rules,
};
use clap::{Args, Parser, Subcommand, ValueEnum};
use rayon::prelude::*;
use std::collections::{BTreeSet, HashSet};
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::time::Instant;

#[derive(Parser)]
#[command(
    name = "aplint",
    version,
    about = "An extremely fast Salesforce Apex linter, written in Rust"
)]
struct Cli {
    #[command(subcommand)]
    command: Command,
}

#[derive(Args)]
struct Selection {
    /// Only run these rules. Each entry is a code (AL401), a code prefix (AL4),
    /// a rule name (EmptyCatchBlock), a category (security) or ALL.
    #[arg(long, value_delimiter = ',')]
    select: Vec<String>,
    /// Skip these rules (same syntax as --select), on top of the config's `ignore`.
    #[arg(long, value_delimiter = ',')]
    ignore: Vec<String>,
    /// Use this config file instead of the nearest aplint.toml.
    #[arg(long, value_name = "PATH", conflicts_with = "isolated")]
    config: Option<PathBuf>,
    /// Ignore all config files.
    #[arg(long)]
    isolated: bool,
}

impl Selection {
    fn config(&self) -> Result<Config> {
        let cwd = std::env::current_dir()?;
        if self.isolated {
            Ok(Config::new(&cwd))
        } else if let Some(p) = &self.config {
            Config::load(p)
        } else {
            Config::discover(&cwd)
        }
    }
}

#[derive(Subcommand)]
enum Command {
    /// Lint .cls and .trigger files under the given paths
    Check {
        #[arg(default_value = ".")]
        paths: Vec<PathBuf>,
        #[command(flatten)]
        selection: Selection,
        #[arg(long, value_enum, default_value_t = Format::Text)]
        format: Format,
        /// Print timing statistics to stderr
        #[arg(long)]
        stats: bool,
        /// Exit with code 0 even when issues are found
        #[arg(long)]
        exit_zero: bool,
        /// Only lint the Apex classes, triggers and flows listed in this package.xml
        /// (repeat to combine manifests)
        #[arg(long, value_name = "PATH")]
        manifest: Vec<PathBuf>,
    },
    /// List available rules
    Rules {
        #[command(flatten)]
        selection: Selection,
        #[arg(long, value_enum, default_value_t = RulesFormat::Text)]
        format: RulesFormat,
    },
}

#[derive(Clone, Copy, ValueEnum)]
enum Format {
    Text,
    Json,
    /// GitHub Actions workflow commands, shown as PR annotations
    Github,
    /// SARIF 2.1.0, for GitHub code scanning and other SARIF viewers
    Sarif,
}

#[derive(Clone, Copy, ValueEnum)]
enum RulesFormat {
    Text,
    Json,
    /// A PMD ruleset XML with the equivalent PMD rules, for side-by-side comparisons
    PmdRuleset,
}

fn main() -> Result<ExitCode> {
    match Cli::parse().command {
        Command::Rules { selection, format } => {
            let config = selection.config()?;
            print_rules(&select_rules(&selection, &config)?, format)?;
            Ok(ExitCode::SUCCESS)
        }
        Command::Check {
            paths,
            selection,
            format,
            stats,
            exit_zero,
            manifest,
        } => {
            let config = selection.config()?;
            let mut linter =
                Linter::with_options(select_rules(&selection, &config)?, config.options.clone());
            let manifest = (!manifest.is_empty())
                .then(|| Manifest::load(&manifest))
                .transpose()?;
            let start = Instant::now();
            let mut files = collect_matching(&paths, &config, |p| {
                is_lintable(p) || linter.has_text_rules_for(p)
            });
            let mut parsed = std::collections::HashMap::new();
            if linter.needs_all_apex() {
                let mut controllers = Vec::new();
                let ApexSources {
                    mut sources,
                    objects,
                    dependencies,
                    configured,
                } = apex_sources(&files, &config)?;
                if linter.rules().iter().any(|r| r.meta().code == "AL310") {
                    let attributes = regex::Regex::new(
                        r#"(?i)\b(?:controller|extensions)\s*=\s*["']([^"']+)["']"#,
                    )?;
                    for path in sources.iter().filter(|p| is_visualforce(p)) {
                        if let Ok(text) = std::fs::read_to_string(path) {
                            for caps in attributes.captures_iter(&text) {
                                controllers.extend(caps[1].split(',').map(|s| s.trim().to_owned()));
                            }
                        }
                    }
                }
                sources.retain(|p| !is_visualforce(p));
                parsed = sources
                    .into_par_iter()
                    .filter_map(|p| {
                        let file = aplint::ApexFile::new(std::fs::read_to_string(&p).ok()?)?;
                        Some((p, file))
                    })
                    .collect();
                linter.set_parsed_apex(parsed.par_iter().map(|(_, file)| file));
                linter.set_visualforce_controllers(&controllers);
                if configured {
                    linter.set_apex_schema(&objects, &dependencies);
                }
            }
            if linter.needs_all_flows() {
                // Before the manifest filter: subflows it leaves out are still called.
                let flows: Vec<(String, String)> = files
                    .par_iter()
                    .filter(|p| p.to_str().is_some_and(aplint::flow::is_flow_path))
                    .filter_map(|p| {
                        let src = std::fs::read_to_string(p).ok()?;
                        Some((p.display().to_string(), src))
                    })
                    .collect();
                linter.set_flows(&flows);
            }
            if let Some(m) = &manifest {
                files.retain(|f| m.includes(f));
                if m.is_empty() {
                    eprintln!("aplint: the manifest lists no Apex classes, triggers or flows");
                }
                for member in m.missing(&files) {
                    eprintln!(
                        "aplint: warning: {member} is in the manifest but has no file under the given paths"
                    );
                }
            }
            let mut diags: Vec<Diagnostic> = files
                .par_iter()
                .flat_map_iter(|p| {
                    let shown = p.display().to_string();
                    let mut diags = if let Some(file) = std::path::absolute(p)
                        .ok()
                        .and_then(|path| parsed.get(&path))
                    {
                        linter.lint_parsed(&shown, file)
                    } else {
                        match std::fs::read_to_string(p) {
                            Ok(src) if src.contains('\0') => return vec![],
                            Ok(src) => linter.lint(&shown, &src),
                            Err(e) if !is_lintable(p) && e.kind() == io::ErrorKind::InvalidData => {
                                return vec![];
                            }
                            Err(e) => {
                                eprintln!("aplint: cannot read {shown}: {e}");
                                return vec![];
                            }
                        }
                    };
                    let ignored = config.ignored_codes(p);
                    if !ignored.is_empty() {
                        diags.retain(|d| !ignored.contains(&d.code));
                    }
                    diags
                })
                .collect();
            diags.sort_by(|a, b| (&a.path, a.line, a.column).cmp(&(&b.path, b.line, b.column)));
            let elapsed = start.elapsed();
            print_diagnostics(&diags, files.len(), linter.rules(), format)?;
            if stats {
                eprintln!(
                    "Checked {} files with {} rules in {:.1?}",
                    files.len(),
                    linter.rules().len(),
                    elapsed
                );
            }
            Ok(if diags.is_empty() || exit_zero {
                ExitCode::SUCCESS
            } else {
                ExitCode::from(1)
            })
        }
    }
}

/// The rules to run: `--select` replaces the config's `select`; `--ignore`
/// adds to the config's `ignore`.
fn select_rules(sel: &Selection, config: &Config) -> Result<Vec<&'static dyn rules::Rule>> {
    let all = rules::all();
    for s in sel.select.iter().chain(&sel.ignore) {
        if !all.iter().any(|r| rules::matches(r.meta(), s)) {
            bail!("unknown rule selector '{s}' (run `aplint rules` to list rules)");
        }
    }
    let select = if sel.select.is_empty() {
        &config.select
    } else {
        &sel.select
    };
    let ignore: Vec<&String> = config.ignore.iter().chain(&sel.ignore).collect();
    Ok(all
        .into_iter()
        .filter(|r| select.is_empty() || select.iter().any(|s| rules::matches(r.meta(), s)))
        .filter(|r| !ignore.iter().any(|s| rules::matches(r.meta(), s)))
        .collect())
}

fn print_rules(rules: &[&dyn rules::Rule], format: RulesFormat) -> Result<()> {
    let mut out = io::stdout().lock();
    match format {
        RulesFormat::Text => {
            for cat in rules::Category::ALL {
                let in_cat: Vec<_> = rules.iter().filter(|r| r.meta().category == cat).collect();
                if in_cat.is_empty() {
                    continue;
                }
                writeln!(out, "{cat}")?;
                for r in in_cat {
                    let m = r.meta();
                    writeln!(
                        out,
                        "  {}  {:<45} {:<7}  {}",
                        m.code,
                        m.name,
                        m.severity.as_str(),
                        m.description
                    )?;
                }
            }
        }
        RulesFormat::Json => {
            let list: Vec<_> = rules
                .iter()
                .map(|r| {
                    let m = r.meta();
                    serde_json::json!({
                        "code": m.code,
                        "name": m.name,
                        "category": m.category.as_str(),
                        "severity": m.severity,
                        "description": m.description,
                        "pmd": m.pmd_ref(),
                        "aliases": m.aliases(),
                    })
                })
                .collect();
            writeln!(out, "{}", serde_json::to_string_pretty(&list)?)?;
        }
        RulesFormat::PmdRuleset => {
            writeln!(out, r#"<?xml version="1.0" encoding="UTF-8"?>"#)?;
            writeln!(
                out,
                r#"<ruleset name="aplint-equivalent" xmlns="http://pmd.sourceforge.net/ruleset/2.0.0" xmlns:xsi="http://www.w3.org/2001/XMLSchema-instance" xsi:schemaLocation="http://pmd.sourceforge.net/ruleset/2.0.0 https://pmd.sourceforge.io/ruleset_2_0_0.xsd">"#
            )?;
            writeln!(
                out,
                "  <description>The PMD rules aplint implements (generated by `aplint rules --format pmd-ruleset`).</description>"
            )?;
            for pmd in rules.iter().filter_map(|r| r.meta().pmd_ref()) {
                writeln!(out, r#"  <rule ref="{pmd}"/>"#)?;
            }
            writeln!(out, "</ruleset>")?;
        }
    }
    Ok(())
}

fn print_diagnostics(
    diags: &[Diagnostic],
    n_files: usize,
    rules: &[&dyn rules::Rule],
    format: Format,
) -> Result<()> {
    let mut out = io::BufWriter::new(io::stdout().lock());
    match format {
        Format::Json => writeln!(out, "{}", serde_json::to_string_pretty(diags)?)?,
        Format::Sarif => writeln!(
            out,
            "{}",
            serde_json::to_string_pretty(&aplint::sarif::to_sarif(diags, rules))?
        )?,
        Format::Text => {
            for d in diags {
                writeln!(
                    out,
                    "{}:{}:{}: {} [{}] {}",
                    d.path, d.line, d.column, d.code, d.rule, d.message
                )?;
            }
            if !diags.is_empty() {
                eprintln!("Found {} issue(s) in {} file(s).", diags.len(), n_files);
            }
        }
        Format::Github => {
            for d in diags {
                let level = match d.severity {
                    Severity::Error => "error",
                    Severity::Warning => "warning",
                    Severity::Info => "notice",
                };
                writeln!(
                    out,
                    "::{level} file={},line={},col={},title={} {}::{}",
                    d.path, d.line, d.column, d.code, d.rule, d.message
                )?;
            }
        }
    }
    out.flush()?;
    Ok(())
}

/// True for Apex classes and triggers, and flows.
fn is_lintable(p: &Path) -> bool {
    aplint::is_apex_path(p) || p.to_str().is_some_and(aplint::flow::is_flow_path)
}

fn is_visualforce(p: &Path) -> bool {
    matches!(
        p.extension().and_then(|s| s.to_str()),
        Some("page" | "component")
    )
}

fn collect_matching(
    paths: &[PathBuf],
    config: &Config,
    include: impl Fn(&Path) -> bool,
) -> Vec<PathBuf> {
    let mut out = Vec::new();
    for root in paths {
        if root.is_file() {
            if !config.is_excluded(root) {
                out.push(root.clone());
            }
            continue;
        }
        let cfg = config.clone();
        // Respects .gitignore / .ignore, like ruff and ripgrep.
        let walker = ignore::WalkBuilder::new(root)
            .filter_entry(move |e| !cfg.is_excluded(e.path()))
            .build();
        for entry in walker.flatten() {
            let p = entry.path();
            if entry.file_type().is_some_and(|t| t.is_file()) && include(p) {
                out.push(p.to_path_buf());
            }
        }
    }
    out
}

struct ApexSources {
    sources: BTreeSet<PathBuf>,
    objects: HashSet<String>,
    dependencies: HashSet<String>,
    configured: bool,
}

fn object_name(p: &Path) -> Option<&str> {
    let file = p.file_name()?.to_str()?;
    file.strip_suffix(".object-meta.xml")
        .or_else(|| file.strip_suffix(".object"))
}

// Keep diagnostic paths separate from the Salesforce package index.
fn apex_sources(files: &[PathBuf], config: &Config) -> Result<ApexSources> {
    let mut configured = false;
    let mut objects = HashSet::new();
    let mut dependencies = HashSet::new();
    let mut apex: BTreeSet<_> = files
        .iter()
        .filter(|p| aplint::is_apex_path(p))
        .filter_map(|p| std::path::absolute(p).ok())
        .collect();
    let dirs: BTreeSet<_> = apex.iter().filter_map(|p| p.parent()).collect();
    let roots: BTreeSet<_> = dirs
        .iter()
        .filter_map(|p| {
            p.ancestors()
                .find(|d| d.join("sfdx-project.json").is_file())
                .map(Path::to_owned)
        })
        .collect();
    for root in roots {
        let json: serde_json::Value =
            serde_json::from_slice(&std::fs::read(root.join("sfdx-project.json"))?)?;
        if let Some(deps) = json["plugins"]["dependencies"].as_array() {
            for ns in deps.iter().filter_map(|dep| dep["namespace"].as_str()) {
                dependencies.insert(ns.trim().to_ascii_lowercase());
            }
        }
        let Some(packages) = json["packageDirectories"].as_array() else {
            continue;
        };
        let paths: Vec<_> = packages
            .iter()
            .filter_map(|p| p["path"].as_str())
            .filter(|dir| {
                Path::new(dir).components().all(|c| {
                    matches!(
                        c,
                        std::path::Component::Normal(_) | std::path::Component::CurDir
                    )
                })
            })
            .map(|dir| root.join(dir))
            .filter(|path| path.is_dir())
            .collect();
        if paths.is_empty() {
            continue;
        }
        configured = true;
        apex.retain(|p| {
            !p.starts_with(&root) || paths.iter().any(|package| p.starts_with(package))
        });
        for path in paths {
            for p in collect_matching(&[path], config, |p| {
                object_name(p).is_some()
                    || is_visualforce(p)
                    || (is_lintable(p) && !p.to_str().is_some_and(aplint::flow::is_flow_path))
            }) {
                if let Some(name) = object_name(&p) {
                    let name = name.to_ascii_lowercase();
                    if let Some(ns) = json["namespace"].as_str().filter(|s| !s.is_empty()) {
                        objects.insert(format!("{}__{}", ns.to_ascii_lowercase(), name));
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
        configured,
    })
}
