use anyhow::{Result, bail};
use aplint::{Linter, diagnostic::Diagnostic, diagnostic::Severity, rules};
use clap::{Args, Parser, Subcommand, ValueEnum};
use rayon::prelude::*;
use std::io::{self, Write};
use std::path::PathBuf;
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
    /// Skip these rules (same syntax as --select).
    #[arg(long, value_delimiter = ',')]
    ignore: Vec<String>,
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
            print_rules(&select_rules(&selection)?, format)?;
            Ok(ExitCode::SUCCESS)
        }
        Command::Check {
            paths,
            selection,
            format,
            stats,
            exit_zero,
        } => {
            let linter = Linter::new(select_rules(&selection)?);
            let start = Instant::now();
            let files = collect_files(&paths);
            let mut diags: Vec<Diagnostic> = files
                .par_iter()
                .flat_map_iter(|p| {
                    let shown = p.display().to_string();
                    match std::fs::read_to_string(p) {
                        Ok(src) => linter.lint(&shown, &src),
                        Err(e) => {
                            eprintln!("aplint: cannot read {shown}: {e}");
                            vec![]
                        }
                    }
                })
                .collect();
            diags.sort_by(|a, b| (&a.path, a.line, a.column).cmp(&(&b.path, b.line, b.column)));
            let elapsed = start.elapsed();
            print_diagnostics(&diags, files.len(), format)?;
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

fn select_rules(sel: &Selection) -> Result<Vec<&'static dyn rules::Rule>> {
    let all = rules::all();
    for s in sel.select.iter().chain(&sel.ignore) {
        if !all.iter().any(|r| rules::matches(r.meta(), s)) {
            bail!("unknown rule selector '{s}' (run `aplint rules` to list rules)");
        }
    }
    Ok(all
        .into_iter()
        .filter(|r| sel.select.is_empty() || sel.select.iter().any(|s| rules::matches(r.meta(), s)))
        .filter(|r| !sel.ignore.iter().any(|s| rules::matches(r.meta(), s)))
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
            for r in rules {
                writeln!(out, r#"  <rule ref="{}"/>"#, r.meta().pmd_ref())?;
            }
            writeln!(out, "</ruleset>")?;
        }
    }
    Ok(())
}

fn print_diagnostics(diags: &[Diagnostic], n_files: usize, format: Format) -> Result<()> {
    let mut out = io::BufWriter::new(io::stdout().lock());
    match format {
        Format::Json => writeln!(out, "{}", serde_json::to_string_pretty(diags)?)?,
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

fn collect_files(paths: &[PathBuf]) -> Vec<PathBuf> {
    let mut out = Vec::new();
    for root in paths {
        if root.is_file() {
            out.push(root.clone());
            continue;
        }
        // Respects .gitignore / .ignore, like ruff and ripgrep.
        for entry in ignore::WalkBuilder::new(root).build().flatten() {
            let p = entry.path();
            if entry.file_type().is_some_and(|t| t.is_file())
                && matches!(
                    p.extension().and_then(|e| e.to_str()),
                    Some("cls" | "trigger")
                )
            {
                out.push(p.to_path_buf());
            }
        }
    }
    out
}
