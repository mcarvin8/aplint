<br />
<div align="center">  
  <img src="https://raw.githubusercontent.com/mcarvin8/aplint-vscode/main/images/icon.png"
      width="128"
      alt="APLint logo">
  <h1 align="center">APLint </h1>

  <p align="center">
    A fast Salesforce linter written in Rust. <br /> <br />
    Check Apex, Flow, Aura, LWC and project text files, and validate Salesforce metadata references locally or in CI with a single native binary.
  </p>
</div>


[![Crates.io](https://img.shields.io/crates/v/aplint.svg)](https://crates.io/crates/aplint)
[![npm version](https://img.shields.io/npm/v/@mcarvin/aplint)](https://www.npmjs.com/package/@mcarvin/aplint)
[![VS Code Marketplace](https://img.shields.io/github/v/release/mcarvin8/aplint-vscode?label=VS%20Code)](https://marketplace.visualstudio.com/items?itemName=mcarvin8.aplint-vscode)
[![GitHub Marketplace](https://img.shields.io/github/v/release/mcarvin8/aplint-action?label=GitHub%20Action)](https://github.com/marketplace/actions/aplint-salesforce-linter)
[![CI](https://github.com/mcarvin8/aplint/workflows/CI/badge.svg)](https://github.com/mcarvin8/aplint/actions)
[![codecov](https://codecov.io/gh/mcarvin8/aplint/graph/badge.svg)](https://codecov.io/gh/mcarvin8/aplint)
[![CodSpeed Badge](https://img.shields.io/endpoint?url=https://codspeed.io/badge.json)](https://codspeed.io/mcarvin8/aplint)

[Website](https://mcarvin8.github.io/aplint/) ? [Rule catalog](https://mcarvin8.github.io/aplint/rules/) ? [Benchmarks](https://mcarvin8.github.io/aplint/benchmarks/) ? [Documentation](https://github.com/mcarvin8/aplint#documentation)

## Why aplint?

- Run without Java, Python, Salesforce CLI or an authenticated org.
- Keep PMD rule names and existing `@SuppressWarnings('PMD.<Rule>')` and `// NOPMD` suppressions.
- Follow data through subflows and resolve Apex references across package directories.
- Run custom Apex XPath rules natively and import supported inline rules from PMD XML.
- Import existing configuration and use a baseline to fail CI only on new findings.

## Performance and parity

aplint parses Apex with [tree-sitter-sfapex](https://github.com/aheber/tree-sitter-sfapex), shares one tree walk across rules and checks files in parallel.
See [release benchmarks](https://mcarvin8.github.io/aplint/benchmarks/) for speed and agreement with PMD, AppExchange, Flow Scanner and Regex checks on real projects. The [Node benchmarks](https://mcarvin8.github.io/aplint/node/) include CLI startup time.

## Installation

### Native binary

Download a prebuilt executable for macOS, Linux or Windows from the [latest release](https://github.com/mcarvin8/aplint/releases/latest) and put it on your `PATH`.

### Cargo

```sh
cargo install aplint
```

### Node.js and npm

With Node.js 22.22.1 or later, install [@mcarvin/aplint](https://www.npmjs.com/package/@mcarvin/aplint) in your project.

```sh
npm install --save-dev @mcarvin/aplint
npx aplint check force-app
```

The standalone Node CLI loads the Rust engine directly. See [aplint-node](https://github.com/mcarvin8/aplint-node) for supported platforms and the JavaScript API.

### VS Code

Install [aplint - Salesforce Linter](https://marketplace.visualstudio.com/items?itemName=mcarvin8.aplint-vscode) from the Marketplace or use the VS Code CLI.

```sh
code --install-extension mcarvin8.aplint-vscode
```

Open an Apex class, trigger or Flow metadata file in a trusted workspace for live diagnostics and quick fixes. The [extension](https://github.com/mcarvin8/aplint-vscode) bundles its own server. For a full project report, run `aplint check .`.

### GitHub Actions

Save this workflow as `.github/workflows/aplint.yml` to annotate pull requests. The [aplint Action](https://github.com/marketplace/actions/aplint-salesforce-linter) downloads and verifies the native binary for your runner.

```yaml
name: Salesforce lint
on: [pull_request]
permissions:
  contents: read
jobs:
  lint:
    runs-on: ubuntu-latest
    steps:
      - uses: actions/checkout@v7
      - uses: mcarvin8/aplint-action@v1
        with:
          paths: force-app
```

The Action reads your project's `aplint.toml` and fails on any finding by default. Set `fail-on-findings: false` under `with` for advisory checks. See [inputs and outputs](https://github.com/mcarvin8/aplint-action#inputs) for version pinning, manifests and baselines.

## Usage

### Quick start

Run from your project root. If you installed the npm package, prefix the commands with `npx`.

```sh
aplint check force-app
aplint check . --select security,AL401
aplint check . --select flow,regex
aplint check . --ignore AvoidDebugStatements
aplint check . --format json
aplint check . --cache --stats
aplint rules
```

Use `--select` and `--ignore` with a category, rule name, code, code prefix or Flow alias. Directory scans respect `.gitignore`. See [rule selectors](https://github.com/mcarvin8/aplint/blob/main/docs/rules.md) for examples.

Use [incremental caching](https://github.com/mcarvin8/aplint/blob/main/docs/ci.md#incremental-caching) for repeated checks. Add `--cache` to reuse unchanged findings and `--stats` to see hit counts.

### Duplicate code

Run `aplint cpd force-app` to find repeated Apex blocks of at least 100 tokens.
Run `aplint cpd force-app --language all` to scan Apex, JavaScript, TypeScript,
HTML, Visualforce and XML together. Matches stay within each language.
See [duplicate detection](https://github.com/mcarvin8/aplint/blob/main/docs/cpd.md)
for thresholds, manifest scope and JSON output.

### Editor integration

Run `aplint server` from an LSP client for live diagnostics, quick fixes and fix all on unsaved files. Use `aplint server --project` to include cross-file Apex references and Flow subflows. See [language server setup](https://github.com/mcarvin8/aplint/blob/main/docs/lsp.md) for client settings and analysis scope.

### Preview safe fixes

```sh
aplint rules --fixable
aplint check force-app --diff
aplint check force-app --fix
```

Use `--diff` to preview changes to test methods, local declarations, braces, annotation casing and whitespace. This includes removal of eligible unused locals. Use `--fix` to write [eligible edits](https://github.com/mcarvin8/aplint/blob/main/docs/autofix.md) and report remaining findings.

## Rules

| Rule family | Built-in rules | Example selector |
| --- | ---: | --- |
| PMD Apex | 68 | `security` for the security category |
| AppExchange Apex | 13 | `appexchange` |
| Flow Scanner | 15 | `flow` |
| [Aura JavaScript](https://github.com/mcarvin8/aplint/blob/main/docs/rules.md#aura-javascript) | 5 | `aura` |
| [Lightning Locker (opt-in)](https://github.com/mcarvin8/aplint/blob/main/docs/rules.md#lightning-locker) | 3 | `locker` |
| [LWC JavaScript and TypeScript](https://github.com/mcarvin8/aplint/blob/main/docs/rules.md#lwc-javascript-and-typescript) | 48 | `lwc` |
| Regex | 6 | `regex` |
| [Salesforce metadata (opt-in)](https://github.com/mcarvin8/aplint/blob/main/docs/rules.md#salesforce-metadata) | 10 | `metadata` |
| [Apex graph preview (opt-in)](https://github.com/mcarvin8/aplint/blob/main/docs/rules.md#apex-graph-preview) | 3 | `graph` |
| **Total** | **171** | `ALL` |

Search the [interactive rule catalog](https://mcarvin8.github.io/aplint/rules/) for default severities and per-rule agreement. Run `aplint rules --isolated --format json` for the full catalog, including opt-in rules.

### Apex graph preview

Run `aplint check . --select graph` to find unimplemented types, database operations
inside loops and repeated mass schema lookups across Apex helper calls. See the
[resolution limits](https://github.com/mcarvin8/aplint/blob/main/docs/rules.md#apex-graph-preview)
before using these findings in CI.

### Salesforce metadata validation

Check permission sets, profiles, Flow calls and LWC imports against local package directories.
Enable only the inventories you have in full. For example, if all local Apex classes are
checked in, add this table to `aplint.toml`.

```toml
[metadata]
complete-apex-classes = true
```

Run `aplint check force-app --select metadata --stats` to check Apex references in those
files. Ordinary scans also include the enabled rules unless your selectors exclude them.
See [metadata configuration](https://github.com/mcarvin8/aplint/blob/main/docs/configuration.md#salesforce-metadata)
for custom objects, fields, subflows and partial checkouts.

### Project-wide Apex rules

`UnusedMethod` and `AvoidInterfaceAsMapKey` use the nearest `sfdx-project.json` to index package directories. Declare namespaces for unavailable managed packages in `plugins.dependencies`. See [project setup and resolution limits](https://github.com/mcarvin8/aplint/blob/main/docs/compatibility.md#project-wide-apex-rules).

#### Reviewing `UnusedMethod` findings

Check [resolution limits and known exceptions](https://github.com/mcarvin8/aplint/blob/main/docs/compatibility.md#reviewing-unusedmethod-findings) before deleting a method.

### Other known differences from PMD

The [compatibility guide](https://github.com/mcarvin8/aplint/blob/main/docs/compatibility.md#other-known-differences-from-pmd) explains where aplint and PMD can report different findings.

### Flow rules

Check `.flow-meta.xml` and Metadata API `.flow` files with `aplint check . --select flow`. [Flow compatibility](https://github.com/mcarvin8/aplint/blob/main/docs/compatibility.md#flow-rules) covers subflows, dataflow and known differences from Flow Scanner.

### Regex rules

The built-in checks scan text, including comments and string literals. Use `--select AL9` for [built-in Regex rules](https://github.com/mcarvin8/aplint/blob/main/docs/rules.md#regex-rules) or `--select regex` to include project rules.

## Configuration

aplint discovers the nearest `aplint.toml` or `.aplint.toml` from the current directory upwards. Use `--config PATH` to choose a file or `--isolated` to skip discovery.

```toml
exclude = ["force-app/legacy"]

[rules.EmptyCatchBlock]
severity = "error"

[rules.CyclomaticComplexity]
methodReportLevel = 15
```

See the [configuration reference](https://github.com/mcarvin8/aplint/blob/main/docs/configuration.md) for rule options, file globs and severity overrides.

### Migrate an existing configuration

```sh
aplint migrate ruleset.xml
aplint migrate code-analyzer.yml --output aplint.toml
```

The first command previews TOML. The second creates a new file. Review warnings for settings that need manual changes. See [migration coverage](https://github.com/mcarvin8/aplint/blob/main/docs/migration.md).

### Custom Apex XPath rules

Add a `[[xpath]]` rule to `aplint.toml` to check parsed Apex without installing PMD or Java.

```toml
[[xpath]]
name = "NoDebug"
expression = "//MethodCallExpression[lower-case(@FullMethodName) = 'system.debug']"
message = "Remove debug logging"
```

Run `aplint check . --select xpath` to check just your XPath rules. To try an existing
ruleset, preview it with `aplint migrate ruleset.xml`. Review the warnings before
replacing any PMD checks. Migration skips unsupported rules and invalid handwritten
expressions fail configuration loading.

See the [supported XPath subset](https://github.com/mcarvin8/aplint/blob/main/docs/configuration.md#custom-apex-xpath-rules)
and [compatibility audit](https://github.com/mcarvin8/aplint/blob/main/docs/xpath-audit.md).

### Custom Regex rules

Add a `[[regex]]` table to `aplint.toml` with a name, pattern, file globs and message. See the [custom rule example](https://github.com/mcarvin8/aplint/blob/main/docs/configuration.md#custom-regex-rules).

### Suppressing findings

Use [inline suppressions and per-file ignores](https://github.com/mcarvin8/aplint/blob/main/docs/configuration.md#suppressing-findings) to limit exceptions to specific findings or files.

## CI integration

By default any finding produces exit code `1`, regardless of severity. Use `--exit-zero` to report findings without failing the job.

### Fail CI only on new findings

Run `aplint check . --generate-baseline` once on the full project and commit `aplint-baseline.json`. In CI, read that snapshot.

```sh
aplint check . --baseline aplint-baseline.json
```

See [baseline matching and refresh](https://github.com/mcarvin8/aplint/blob/main/docs/ci.md#fail-ci-only-on-new-findings) before updating the snapshot.

### Linting only what a pull request changes

Use `aplint check force-app --manifest changes/package.xml` to report findings for the supported members of a [deployment manifest](https://github.com/mcarvin8/aplint/blob/main/docs/ci.md#linting-only-what-a-pull-request-changes).

### GitHub code scanning

Use `--format github` for Actions annotations or `--format sarif` for code scanning. See the [SARIF upload workflow](https://github.com/mcarvin8/aplint/blob/main/docs/ci.md#github-code-scanning).

## Rust library

Use `Workspace` to scan a project or `Linter` to check source text. Start with the [Rust example](https://github.com/mcarvin8/aplint/blob/main/docs/rust-api.md) or browse the [API reference](https://docs.rs/aplint).

## Documentation

| Guide | Topics |
| --- | --- |
| [Configuration](https://github.com/mcarvin8/aplint/blob/main/docs/configuration.md) | Rule options, severity, custom Regex and XPath rules, and suppressions |
| [Migration](https://github.com/mcarvin8/aplint/blob/main/docs/migration.md) | PMD XML and Code Analyzer YAML |
| [Custom Apex XPath rules](https://github.com/mcarvin8/aplint/blob/main/docs/configuration.md#custom-apex-xpath-rules) | Check Apex classes, methods, calls and statements using annotations, modifiers and sibling order |
| [PMD XPath audit](https://github.com/mcarvin8/aplint/blob/main/docs/xpath-audit.md) | Custom Apex rulesets, compatibility gaps and proposed support |
| [Continuous integration](https://github.com/mcarvin8/aplint/blob/main/docs/ci.md) | Baselines, manifests and GitHub code scanning |
| [Rules](https://github.com/mcarvin8/aplint/blob/main/docs/rules.md) | Selectors, categories and file scope |
| [Compatibility](https://github.com/mcarvin8/aplint/blob/main/docs/compatibility.md) | Project setup, semantic resolution and known differences |
| [Rust API](https://github.com/mcarvin8/aplint/blob/main/docs/rust-api.md) | Workspace scans and embedding the CLI |
| [Benchmarks](https://github.com/mcarvin8/aplint/blob/main/docs/benchmarks.md) | Methodology, reproduction and continuous checks |
| [Language server](https://github.com/mcarvin8/aplint/blob/main/docs/lsp.md) | Editor configuration, diagnostics and code actions |
| [Safe autofixes](https://github.com/mcarvin8/aplint/blob/main/docs/autofix.md) | Preview, apply and verify edits |
| [LWC and Aura audit](https://github.com/mcarvin8/aplint/blob/main/docs/lwc-audit.md) | Proposed Lightning rules and Code Analyzer coverage |
| [Metadata benchmarks](https://github.com/mcarvin8/aplint/blob/main/docs/benchmarks.md#metadata-validation) | Full, cached, manifest and rename scans on five projects |
| [Metadata validation audit](https://github.com/mcarvin8/aplint/blob/main/docs/metadata-audit.md) | Cross-component references, partial projects and resolution limits |
| [Graph Engine audit](https://github.com/mcarvin8/aplint/blob/main/docs/graph-engine-audit.md) | Native Apex analysis feasibility and proposed validation |
| [Autofix audit](https://github.com/mcarvin8/aplint/blob/main/docs/fixability.md) | Proposed edits and safety constraints |

## Roadmap

Upcoming work includes broader autofix coverage and additional Salesforce checks. See the [roadmap](https://github.com/mcarvin8/aplint/blob/main/docs/roadmap.md) for completed milestones and planned work.

## Contributing

See the [contributing guide](https://github.com/mcarvin8/aplint/blob/main/CONTRIBUTING.md).

## License

MIT
