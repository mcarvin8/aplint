# Rust library

Use `Workspace` to scan files and directories with the same rule selection, Salesforce package discovery, subflow analysis and filtering as `aplint check`. Use `Linter` to check a source string.

```rust
use aplint::{Workspace, config::Config};
use std::path::Path;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let config = Config::discover(Path::new("."))?;
    let workspace = Workspace::new(config)?;
    let report = workspace.lint(&["force-app"])?;
    for warning in report.warnings {
        eprintln!("{warning}");
    }
    for d in report.diagnostics {
        println!("{}:{}:{} {} {}", d.path, d.line, d.column, d.code, d.message);
    }
    Ok(())
}
```

`Workspace::with_selectors` applies the CLI's selection and ignore overrides. Use `.with_manifests(&["package.xml"])?` to limit findings while keeping the project context. Each `lint` call reads the current source files and rebuilds indexes. Create a new workspace to reload configuration or manifests. Relative paths resolve from the process working directory.

`WorkspaceResult` is serializable and contains `diagnostics`, `warnings` and `files_checked`. The file count includes selected files skipped during reading, matching the CLI's `--stats` count.

Use `aplint::run_cli(["check", "force-app", "--format", "json"])?` to run the same CLI in a host process. Omit the executable name. The function writes to standard output and standard error and returns a status code without exiting. Help and version return `0`, findings return `1` unless `--exit-zero` is set, and invalid arguments return `2`. Configuration, workspace and I/O errors return `Err` to the host.

## Baselines

Rust callers can use `Workspace::generate_baseline` and `Workspace::lint_with_baseline`. The former returns the complete report and the latter returns unmatched findings.

## Custom rules

Rust callers can use `Workspace::lint` for filesystem scans, `Workspace::linter` for source text, and `Workspace::custom_rules` for the selected custom rules. Use `sarif::workspace_report` to include their descriptors. Diagnostic `code` and `rule` fields now use `Cow<'static, str>` so built-in IDs stay borrowed and custom IDs can be owned.

## Preview and apply fixes

`Workspace::plan_fixes` returns the original report and validated file changes without modifying the workspace. Pass a baseline path as the second argument to filter known findings.

```rust
use aplint::{Workspace, config::Config};
use std::path::Path;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let workspace = Workspace::new(Config::discover(Path::new("."))?)?;
    let (_, plans) = workspace.plan_fixes(&["force-app"], None)?;
    for plan in &plans {
        print!("{}", plan.diff());
    }
    Ok(())
}
```

Call `plan.apply()?` for each approved file and run another workspace scan to report remaining findings. See [autofix safety checks](autofix.md#safety-checks).

[Back to the documentation index](../README.md#documentation)
