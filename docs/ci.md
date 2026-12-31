# Continuous integration

The exit code is `1` when any issue is found (`--exit-zero` turns that off), so you can use it directly as a CI gate.

Use a baseline to filter existing findings, a deployment manifest to limit the files reported, or both. Generate the baseline with a full scan before adding a manifest filter.

## Incremental caching

Run the same command twice to see how many results aplint can reuse.

```sh
aplint check . --cache --stats
```

Caching is opt-in. Each run still discovers files and hashes their contents. A matching
file and project context skips parsing and linting. The CLI writes hit counts to stderr
with `--stats`, leaving JSON and SARIF output unchanged.

- **Hits** reuse all findings, including clean results.
- **Partial hits** reuse local findings in unchanged Apex files when the project index
  changes. The CLI rebuilds the index and rechecks the selected
  cross-file rules, UnusedMethod and AvoidInterfaceAsMapKey.
- **Misses** run all selected checks for the file. When subflow analysis is enabled,
  changing, adding or removing a Flow invalidates its folder.

The engine version, configuration contents, working directory, config root and selected
rules must match. A manifest filters the report after dependency discovery. The current
baseline applies to cached findings on every run. Fixes, diff previews and baseline
generation always scan fresh.

The CLI stores a disposable snapshot in `.aplint_cache/` under the working directory.
It includes paths and diagnostic messages, which can contain project details. Keep it
out of source control and reuse it only from trusted jobs. A missing or corrupt cache
is rebuilt. Delete the directory to clear it or omit `--cache` to bypass it.

## Fail CI only on new findings

Capture existing findings once from a full scan. Commit the resulting `aplint-baseline.json` alongside your config.

```sh
aplint check . --generate-baseline
git add aplint-baseline.json
```

In CI, read the committed baseline on every run.

```sh
aplint check . --baseline aplint-baseline.json
```

Only unmatched findings appear in text, JSON, GitHub annotations and SARIF. They cause exit code `1` unless you pass `--exit-zero`. A check never updates the file. You can use the same baseline for a subset of paths or with `--manifest`. A missing or invalid baseline fails the check.

Each entry records a path relative to the baseline directory, a rule ID and a SHA-256 fingerprint of the message and source line. The file contains no source text or diagnostic messages. Moving a line, changing line endings or adjusting severity preserves the match. Renaming a file or editing the flagged line, including its whitespace, can produce a new finding. Identical findings match one for one. A fixed finding stays in the baseline until you refresh it, so an identical reintroduction can still match.

To refresh, rerun generation on the full project and review the diff before committing. Generation replaces the entire snapshot, including any entries outside the scan scope, and exits successfully when it saves findings. Use `aplint check . --generate-baseline config/known.json` for a custom path in an existing directory. The active baseline file is excluded from the scan.

Rust callers can use `Workspace::generate_baseline` and `Workspace::lint_with_baseline`. The former returns the complete report and the latter returns unmatched findings.

## Linting only what a pull request changes

`--manifest` limits a run to the `ApexClass`, `ApexTrigger`, `Flow`, `PermissionSet`, `Profile`, `AuraDefinitionBundle` and `LightningComponentBundle` members of a `package.xml` (`*` means all of that type; other metadata types are ignored). Repeat it to combine manifests. With [sfdx-git-delta](https://github.com/scolladon/sfdx-git-delta), a pull request can lint just the members it changes.

```sh
sf sgd source delta --from origin/main --to HEAD --output-dir changes
aplint check force-app --manifest changes/package/package.xml
```

Pass the deployment manifest. Deleted files in `destructiveChanges.xml` have nothing to lint.
A manifest with no supported members produces no findings. A named member with no matching
file under the given paths produces a warning.

With [metadata rules](rules.md#salesforce-metadata) enabled, a manifest containing only a `PermissionSet`, `Profile`, `Flow` or `LightningComponentBundle`
still resolves classes, objects, fields and subflows from all package directories.
A manifest listing a changed target skips callers outside the manifest. Run a full check
after deleting or renaming a target to find stale references. Cached scans recheck
selected metadata callers on every run, including LWC imports whose Apex or schema targets may have changed.

## GitHub code scanning

For pull request annotations, use the [GitHub Actions quick start](../README.md#github-actions).
For code scanning, enable it in your repository and use these job permissions and steps.
The Action writes SARIF even when findings exist. Installation and scan errors still fail the job.

```yaml
permissions:
  contents: read
  security-events: write
steps:
  - uses: actions/checkout@v7
  - uses: mcarvin8/aplint-action@v1
    id: lint
    with:
      paths: force-app
      format: sarif
      fail-on-findings: false
  - uses: github/codeql-action/upload-sarif@v4
    with:
      sarif_file: ${{ steps.lint.outputs.report }}
      category: aplint
```

Run aplint from the repository root so file paths in the SARIF log are relative to it. Each rule links to PMD's documentation for the rule (Flow and Regex rules link to Code Analyzer).

[Back to the documentation index](../README.md#documentation)
