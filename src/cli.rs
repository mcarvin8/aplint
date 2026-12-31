use crate::cpd::{Language, LanguageDuplicate};
use crate::{Workspace, config::Config, diagnostic::Diagnostic, diagnostic::Severity, rules};
use anyhow::Result;
use clap::{Args, Parser, Subcommand, ValueEnum};
use std::ffi::OsString;
use std::io::{self, Write};
use std::path::PathBuf;
use std::time::Instant;

#[derive(Parser)]
#[command(
    name = "aplint",
    version,
    about = "An extremely fast Salesforce linter, written in Rust"
)]
struct Cli {
    #[command(subcommand)]
    command: Command,
}

#[derive(Args)]
struct Selection {
    /// Only run these rules. Each entry is a code (AL401), a code prefix (AL4),
    /// a rule name (EmptyCatchBlock), a category (security) or ALL. Metadata checks also require [metadata] inventory settings.
    #[arg(long, value_delimiter = ',')]
    select: Vec<String>,
    /// Skip these rules (same syntax as --select), on top of the config's `ignore`.
    #[arg(long, value_delimiter = ',')]
    ignore: Vec<String>,
    #[command(flatten)]
    project_config: ProjectConfig,
}

#[derive(Args)]
struct ProjectConfig {
    /// Use this config file instead of the nearest aplint.toml.
    #[arg(long, value_name = "PATH", conflicts_with = "isolated")]
    config: Option<PathBuf>,
    /// Ignore all config files.
    #[arg(long)]
    isolated: bool,
}

impl Selection {
    fn workspace(self) -> Result<Workspace> {
        self.workspace_at(&std::env::current_dir()?)
    }

    fn workspace_at(&self, cwd: &std::path::Path) -> Result<Workspace> {
        Workspace::with_selectors(
            self.project_config.config_at(cwd)?,
            &self.select,
            &self.ignore,
        )
    }
}

impl ProjectConfig {
    fn config_at(&self, cwd: &std::path::Path) -> Result<Config> {
        let config = if self.isolated {
            Config::new(cwd)
        } else if let Some(p) = &self.config {
            Config::load(p)?
        } else {
            Config::discover(cwd)?
        };
        Ok(config)
    }
}

#[derive(Subcommand)]
enum Command {
    /// Run the Language Server Protocol over stdin and stdout.
    #[command(alias = "lsp")]
    Server {
        /// Index workspace Apex and Flow files for cross-file diagnostics.
        #[arg(long)]
        project: bool,
        #[command(flatten)]
        selection: Selection,
    },
    /// Lint Salesforce source files under the given paths
    Check {
        #[arg(default_value = ".")]
        paths: Vec<PathBuf>,
        #[command(flatten)]
        selection: Selection,
        #[arg(long, value_enum, default_value_t = Format::Text)]
        format: Format,
        /// Reuse unchanged findings in .aplint_cache under the working directory.
        #[arg(long)]
        cache: bool,
        /// Print timing statistics to stderr
        #[arg(long)]
        stats: bool,
        /// Exit with code 0 even when issues are found
        #[arg(long)]
        exit_zero: bool,
        /// Apply safe fixes and report remaining findings.
        #[arg(long, conflicts_with_all=["diff","generate_baseline"])]
        fix: bool,
        /// Preview safe fixes as a unified diff without writing files.
        #[arg(long, conflicts_with_all=["format","generate_baseline"])]
        diff: bool,
        /// Report only findings absent from this baseline.
        #[arg(long, value_name = "PATH")]
        baseline: Option<PathBuf>,
        /// Save current findings and exit successfully (default aplint-baseline.json).
        #[arg(long, value_name = "PATH", num_args=0..=1, default_missing_value="aplint-baseline.json", conflicts_with="baseline")]
        generate_baseline: Option<PathBuf>,
        /// Limit findings to supported members in this package.xml
        /// (repeat to combine manifests)
        #[arg(long, value_name = "PATH")]
        manifest: Vec<PathBuf>,
    },
    /// Detect duplicate blocks in Apex, JavaScript, TypeScript, HTML, Visualforce or XML.
    Cpd {
        #[arg(default_value = ".")]
        paths: Vec<PathBuf>,
        #[command(flatten)]
        project_config: ProjectConfig,
        /// Scan one language or use all to scan each language independently.
        #[arg(long, value_parser = cpd_languages(), default_value = "apex")]
        language: String,
        /// Shortest duplicate block to report, in tokens.
        #[arg(long, default_value = "100")]
        minimum_tokens: std::num::NonZeroUsize,
        /// Limit both sides of a match to selected package.xml members.
        #[arg(long, value_name = "PATH")]
        manifest: Vec<PathBuf>,
        #[arg(long, value_enum, default_value_t = CpdFormat::Text)]
        format: CpdFormat,
        /// Exit with code 0 even when duplicates are found.
        #[arg(long)]
        exit_zero: bool,
    },
    /// Convert PMD ruleset XML or Code Analyzer YAML to aplint.toml.
    Migrate {
        /// Source ruleset.xml or code-analyzer.yml.
        input: PathBuf,
        /// Write a new file instead of printing TOML to stdout.
        #[arg(short, long, value_name = "PATH")]
        output: Option<PathBuf>,
    },
    /// List available rules
    Rules {
        /// Only list rules that support safe fixes.
        #[arg(long)]
        fixable: bool,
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

fn cpd_languages() -> clap::builder::PossibleValuesParser {
    let values = Language::value_variants()
        .iter()
        .filter_map(ValueEnum::to_possible_value);
    clap::builder::PossibleValuesParser::new(
        values.chain([clap::builder::PossibleValue::new("all")]),
    )
}

#[derive(Clone, Copy, ValueEnum)]
enum CpdFormat {
    Text,
    Json,
}

#[derive(Clone, Copy, ValueEnum)]
enum RulesFormat {
    Text,
    Json,
    /// A PMD ruleset XML with the equivalent PMD rules, for side-by-side comparisons
    PmdRuleset,
}

/// Run the aplint CLI in the calling process, writing to stdout and stderr.
///
/// Pass arguments **without** the executable name. Returns 0 for success,
/// help or version, 1 for findings unless `--exit-zero` is set, and 2 for
/// invalid CLI syntax. The caller decides whether to exit.
///
/// Configuration, workspace and output errors are returned to the caller.
/// Use [`Workspace`] for structured diagnostics without terminal output.
///
/// ```no_run
/// let status = aplint::run_cli(["check", "force-app", "--format", "json"])?;
/// # Ok::<(), anyhow::Error>(())
/// ```
pub fn run_cli(args: impl IntoIterator<Item = impl Into<OsString>>) -> Result<u8> {
    let name = OsString::from(format!("aplint{}", std::env::consts::EXE_SUFFIX));
    let argv = std::iter::once(name).chain(args.into_iter().map(Into::into));
    let cli = match Cli::try_parse_from(argv) {
        Ok(cli) => cli,
        Err(error) => {
            // Clap also uses this path to display --help and --version.
            error.print()?;
            return Ok(error.exit_code() as u8);
        }
    };
    match cli.command {
        Command::Cpd {
            paths,
            project_config,
            minimum_tokens,
            language,
            manifest,
            format,
            exit_zero,
        } => {
            let config = project_config.config_at(&std::env::current_dir()?)?;
            let scope = (!manifest.is_empty())
                .then(|| crate::manifest::Manifest::load(&manifest))
                .transpose()?;
            let all = language == "all";
            let groups = if all {
                crate::cpd::scan_all(&paths, &config, scope.as_ref(), minimum_tokens)?
            } else {
                let language = Language::from_str(&language, false).map_err(anyhow::Error::msg)?;
                crate::cpd::scan(&paths, &config, scope.as_ref(), minimum_tokens, language)?
                    .into_iter()
                    .map(|group| LanguageDuplicate { language, group })
                    .collect()
            };
            let mut out = io::stdout().lock();
            match format {
                CpdFormat::Json => {
                    if all {
                        serde_json::to_writer_pretty(&mut out, &groups)?;
                    } else {
                        let plain: Vec<_> = groups.iter().map(|entry| &entry.group).collect();
                        serde_json::to_writer_pretty(&mut out, &plain)?;
                    }
                    writeln!(out)?;
                }
                CpdFormat::Text => {
                    for LanguageDuplicate { language, group } in &groups {
                        writeln!(
                            out,
                            "DetectCopyPasteFor{language:?}: {} tokens in {} locations",
                            group.tokens,
                            group.locations.len()
                        )?;
                        for site in &group.locations {
                            writeln!(
                                out,
                                "  {}:{}:{}-{}:{}",
                                site.path.display(),
                                site.start_line,
                                site.start_column,
                                site.end_line,
                                site.end_column
                            )?;
                        }
                    }
                    writeln!(out, "Found {} duplicate block(s).", groups.len())?;
                }
            }
            Ok(u8::from(!exit_zero && !groups.is_empty()))
        }
        Command::Server { selection, project } => crate::lsp::run(|root| {
            let mut workspace = selection.workspace_at(root)?;
            if project {
                workspace.index_editor(root)?;
            }
            Ok(workspace)
        }),
        Command::Migrate { input, output } => {
            crate::migrate::run(&input, output.as_deref())?;
            Ok(0)
        }
        Command::Rules {
            selection,
            format,
            fixable,
        } => {
            let mut config = selection
                .project_config
                .config_at(&std::env::current_dir()?)?;
            // An unfiltered inventory includes opt-in checks as well.
            if config.select.is_empty() {
                config.select.push("ALL".into());
            }
            let inventory = config.rule_inventory(&selection.select, &selection.ignore)?;
            config.select_custom(&selection.select, &selection.ignore);
            print_rules(&inventory, &config.custom, format, fixable)?;
            Ok(0)
        }
        Command::Check {
            paths,
            selection,
            format,
            stats,
            cache,
            exit_zero,
            manifest,
            baseline,
            generate_baseline,
            fix,
            diff,
        } => {
            let workspace = selection.workspace()?.with_manifests(&manifest)?;
            let start = Instant::now();
            let mut unchanged = None;
            if fix || diff {
                let (before, plans) = workspace.plan_fixes(&paths, baseline.as_deref())?;
                if diff {
                    for warning in &before.warnings {
                        writeln!(io::stderr(), "aplint: {warning}")?;
                    }
                    let mut out = io::stdout().lock();
                    for plan in &plans {
                        write!(out, "{}", plan.diff())?;
                    }
                    return Ok(u8::from(!plans.is_empty() && !exit_zero));
                }
                for plan in &plans {
                    plan.apply()?;
                }
                if plans.is_empty() {
                    unchanged = Some(before);
                } else {
                    writeln!(io::stderr(), "Fixed {} file(s).", plans.len())?;
                }
            }
            let mut cache_stats = None;
            let result = if let Some(report) = unchanged {
                report
            } else if let Some(path) = &generate_baseline {
                workspace.generate_baseline(&paths, path)?
            } else if cache && !fix {
                let (report, counts) = workspace.lint_cached(&paths, baseline.as_deref())?;
                cache_stats = Some(counts);
                report
            } else if let Some(path) = &baseline {
                workspace.lint_with_baseline(&paths, path)?
            } else {
                workspace.lint(&paths)?
            };
            let elapsed = start.elapsed();
            for warning in &result.warnings {
                writeln!(io::stderr(), "aplint: {warning}")?;
            }
            if let Some(path) = &generate_baseline {
                writeln!(
                    io::stderr(),
                    "Saved {} findings to {}",
                    result.diagnostics.len(),
                    path.display()
                )?;
            } else {
                print_diagnostics(
                    &result.diagnostics,
                    result.files_checked,
                    &workspace,
                    format,
                )?;
            }
            if stats {
                if let Some(counts) = cache_stats {
                    writeln!(
                        io::stderr(),
                        "Cache: hits={}, partial={}, misses={}",
                        counts.hits,
                        counts.partial,
                        counts.misses
                    )?;
                }
                writeln!(
                    io::stderr(),
                    "Checked {} files with {} rules in {:.1?}",
                    result.files_checked,
                    workspace.rules().len() + workspace.custom_rules().len(),
                    elapsed
                )?;
            }
            Ok(
                if generate_baseline.is_some() || result.diagnostics.is_empty() || exit_zero {
                    0
                } else {
                    1
                },
            )
        }
    }
}

fn print_rules(
    inventory: &[&dyn rules::Rule],
    custom: &[crate::config::CustomRule],
    format: RulesFormat,
    fixable: bool,
) -> Result<()> {
    let rules: Vec<_> = inventory
        .iter()
        .filter(|rule| !fixable || crate::fix::fixable(rule.meta().code))
        .collect();
    let custom = if fixable { &[][..] } else { custom };
    let mut out = io::stdout().lock();
    match format {
        RulesFormat::Text => {
            for cat in rules::Category::ALL
                .iter()
                .map(|c| c.as_str())
                .chain(["xpath"])
            {
                let in_cat: Vec<_> = rules
                    .iter()
                    .filter(|r| r.meta().category.as_str() == cat)
                    .collect();
                let names = custom.iter().filter(|r| r.category() == cat);
                if in_cat.is_empty() && names.clone().next().is_none() {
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
                for rule in names {
                    writeln!(
                        out,
                        "  {:<45} {:<7}  {}",
                        rule.name,
                        rule.severity.as_str(),
                        rule.message
                    )?;
                }
            }
        }
        RulesFormat::Json => {
            let mut list: Vec<_> = rules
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
            list.extend(custom.iter().map(|r| {
                serde_json::json!({
                    "code": r.name, "name": r.name, "category": r.category(), "severity": r.severity,
                    "description": r.message, "pmd": null, "aliases": [],
                })
            }));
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
    workspace: &Workspace,
    format: Format,
) -> Result<()> {
    let mut out = io::BufWriter::new(io::stdout().lock());
    match format {
        Format::Json => writeln!(out, "{}", serde_json::to_string_pretty(diags)?)?,
        Format::Sarif => writeln!(
            out,
            "{}",
            serde_json::to_string_pretty(&crate::sarif::workspace_report(diags, workspace))?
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
                writeln!(
                    io::stderr(),
                    "Found {} issue(s) in {} file(s).",
                    diags.len(),
                    n_files
                )?;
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
