# Continuous integration

The exit code is `1` when any issue is found (`--exit-zero` turns that off), so you can use it directly as a CI gate.

Use a baseline to filter existing findings, a deployment manifest to limit the files reported, or both. Generate the baseline with a full scan before adding a manifest filter.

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

`--manifest` limits a run to the `ApexClass`, `ApexTrigger` and `Flow` members of a `package.xml` (`*` means all of that type; other metadata types are ignored). Repeat it to combine manifests. With [sfdx-git-delta](https://github.com/scolladon/sfdx-git-delta), a pull request's checks can lint just the classes, triggers and flows it changes:

```sh
sf sgd source delta --from origin/main --to HEAD --output-dir changes
aplint check force-app --manifest changes/package/package.xml
```

Pass the deployment manifest, not `destructiveChanges.xml`: deleted files have nothing to lint. A manifest with no Apex or Flow members lints nothing and exits `0`, so a pull request that changes no Apex passes. A member with no matching file under the given paths prints a warning, not an error.

## GitHub code scanning

Upload SARIF output to show findings in the repository's Security tab and on pull requests:

```yaml
permissions:
  contents: read
  security-events: write
steps:
  - uses: actions/checkout@v7
  - name: Install aplint
    run: gh release download --repo mcarvin8/aplint --pattern '*-x86_64-unknown-linux-gnu.tar.gz' -O - | sudo tar xz -C /usr/local/bin
    env:
      GH_TOKEN: ${{ github.token }}
  - run: aplint check force-app --format sarif --exit-zero > aplint.sarif
  - uses: github/codeql-action/upload-sarif@v4
    with:
      sarif_file: aplint.sarif
      category: aplint
```

Run aplint from the repository root so file paths in the SARIF log are relative to it. Each rule links to PMD's documentation for the rule (Flow and Regex rules link to Code Analyzer).

[Back to the documentation index](../README.md#documentation)
