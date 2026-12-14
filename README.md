# aplint

[![Crates.io](https://img.shields.io/crates/v/aplint.svg)](https://crates.io/crates/aplint)
[![CI](https://github.com/mcarvin8/aplint/workflows/CI/badge.svg)](https://github.com/mcarvin8/aplint/actions)
[![codecov](https://codecov.io/gh/mcarvin8/aplint/graph/badge.svg)](https://codecov.io/gh/mcarvin8/aplint)
[![CodSpeed Badge](https://img.shields.io/endpoint?url=https://codspeed.io/badge.json)](https://codspeed.io/mcarvin8/aplint)

An extremely fast Salesforce Apex linter, written in Rust.

- **No Java.** A single native binary. No JDK, PMD install or Code Analyzer setup.
- **Fast.** Parses with [tree-sitter-sfapex](https://github.com/aheber/tree-sitter-sfapex), walks each tree once for all rules, and lints files in parallel. It checks ~1,500 classes from apex-recipes, NebulaLogger, fflib-apex-common and NPSP in about 1.4 s.
- **PMD-compatible.** Every rule has the same name as the PMD Apex rule it mirrors, and PMD's `@SuppressWarnings('PMD.<Rule>')` and `// NOPMD` suppressions work unchanged. The [Compare with PMD](.github/workflows/compare.yml) workflow measures speed and per-rule parity against PMD on real projects.

## Installation

```sh
cargo install aplint
```

Prebuilt binaries for macOS, Linux and Windows are attached to each [GitHub release](https://github.com/mcarvin8/aplint/releases).

## Usage

```sh
aplint check force-app                 # lint all .cls / .trigger files (respects .gitignore)
aplint check . --select security       # a category
aplint check . --select AL5,AL401      # a code prefix and a single rule
aplint check . --ignore AvoidDebugStatements
aplint check . --format json           # machine-readable output
aplint check . --format github         # GitHub Actions annotations
aplint check . --format sarif          # SARIF 2.1.0, for GitHub code scanning
aplint check . --stats                 # timing
aplint check force-app --manifest package.xml  # only the classes and triggers in a manifest
aplint rules                           # list rules
aplint rules --format pmd-ruleset      # the equivalent PMD ruleset XML
```

Selectors (`--select`, `--ignore`) accept a rule code (`AL401`), a code prefix (`AL4`), a rule name (`EmptyCatchBlock`), a category (`errorprone`) or `ALL`.

The exit code is `1` when any issue is found (`--exit-zero` turns that off), so you can use it directly as a CI gate.

### Linting only what a pull request changes

`--manifest` limits a run to the `ApexClass` and `ApexTrigger` members of a `package.xml` (`*` means all of that type; other metadata types are ignored). Repeat it to combine manifests. With [sfdx-git-delta](https://github.com/scolladon/sfdx-git-delta), a pull request's checks can lint just the classes and triggers it changes:

```sh
sf sgd source delta --from origin/main --to HEAD --output-dir changes
aplint check force-app --manifest changes/package/package.xml
```

Pass the deployment manifest, not `destructiveChanges.xml`: deleted files have nothing to lint. A manifest with no Apex members lints nothing and exits `0`, so a pull request that changes no Apex passes. A member with no matching file under the given paths prints a warning, not an error.

### GitHub code scanning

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

Run aplint from the repository root so file paths in the SARIF log are relative to it. Each rule links to PMD's documentation for the rule.

### Configuration

aplint reads the nearest `aplint.toml` (or `.aplint.toml`) in the current directory or one of its parents. `--config <path>` picks a file and `--isolated` ignores config files.

```toml
# Rules to run (default: all) and to skip. Same selectors as the CLI.
select = ["ALL"]
ignore = ["AL207"]

# Files and directories not to lint, on top of .gitignore.
exclude = ["force-app/main/legacy", "*_Mock.cls"]

# Rules to skip in some files.
[per-file-ignores]
"*_Test.cls" = ["AL108", "design"]

# Rule options, named after the PMD rule properties (defaults shown).
[rules.CyclomaticComplexity]
methodReportLevel = 10
classReportLevel = 40

[rules.CognitiveComplexity]
methodReportLevel = 15
classReportLevel = 50

[rules.StdCyclomaticComplexity]
reportLevel = 10
showClassesComplexity = true
showMethodsComplexity = true

[rules.AvoidDeeplyNestedIfStmts]
problemDepth = 3

[rules.ExcessiveParameterList]
minimum = 4

[rules.OneDeclarationPerLine]
strictMode = false
reportInForLoopInitializer = true

[rules.DebugsShouldUseLoggingLevel]
strictMode = false
```

Patterns are globs relative to the config file's directory. A pattern without `/` matches a file or directory name anywhere (`legacy`, `*_Mock.cls`); one with `/` matches a path from the config's directory (`force-app/main/legacy`, `**/generated/*.cls`). Excluding a directory excludes everything under it, and `exclude` also applies to files named on the command line.

`--select` on the command line replaces the config's `select`; `--ignore` adds to its `ignore`. Unknown keys, rules, selectors and options are errors, so typos don't go unnoticed.

### Suppressing findings

```apex
@SuppressWarnings('PMD.AvoidDebugStatements, PMD.EmptyCatchBlock')  // class, method, constructor or field
public class Foo { }

@SuppressWarnings('PMD')            // all rules
@SuppressWarnings('aplint:AL401')   // one aplint rule

System.debug('x'); // NOPMD

// aplint-disable-next-line AL502,EmptyCatchBlock
// aplint-disable-next-line          (all rules)
```

## Rules

Codes encode PMD's category: `AL1xx` best practices, `AL2xx` code style, `AL3xx` design, `AL4xx` error prone, `AL5xx` performance, `AL6xx` security. Thresholds match PMD's defaults (for example `CyclomaticComplexity` at 10, `ExcessiveParameterList` at 4, `AvoidDeeplyNestedIfStmts` at depth 3).

| Code | Rule (= PMD rule) | Category | Severity |
|------|-------------------|----------|----------|
| AL101 | ApexUnitTestClassShouldHaveAsserts | bestpractices | warning |
| AL102 | ApexAssertionsShouldIncludeMessage | bestpractices | info |
| AL103 | ApexUnitTestMethodShouldHaveIsTestAnnotation | bestpractices | warning |
| AL104 | ApexUnitTestShouldNotUseSeeAllDataTrue | bestpractices | warning |
| AL105 | AvoidGlobalModifier | bestpractices | warning |
| AL106 | AvoidLogicInTrigger | bestpractices | warning |
| AL107 | DebugsShouldUseLoggingLevel | bestpractices | info |
| AL108 | UnusedLocalVariable | bestpractices | warning |
| AL201 | ClassNamingConventions | codestyle | info |
| AL202 | MethodNamingConventions | codestyle | info |
| AL203 | IfStmtsMustUseBraces | codestyle | info |
| AL204 | IfElseStmtsMustUseBraces | codestyle | info |
| AL205 | ForLoopsMustUseBraces | codestyle | info |
| AL206 | WhileLoopsMustUseBraces | codestyle | info |
| AL207 | OneDeclarationPerLine | codestyle | info |
| AL301 | AvoidDeeplyNestedIfStmts | design | warning |
| AL302 | ExcessiveParameterList | design | info |
| AL303 | CyclomaticComplexity | design | warning |
| AL304 | CognitiveComplexity | design | warning |
| AL305 | StdCyclomaticComplexity | design | warning |
| AL401 | EmptyCatchBlock | errorprone | warning |
| AL402 | AvoidHardcodingId | errorprone | error |
| AL403 | AvoidDirectAccessTriggerMap | errorprone | error |
| AL404 | EmptyIfStmt | errorprone | warning |
| AL405 | EmptyWhileStmt | errorprone | warning |
| AL406 | EmptyTryOrFinallyBlock | errorprone | warning |
| AL407 | MethodWithSameNameAsEnclosingClass | errorprone | error |
| AL408 | OverrideBothEqualsAndHashcode | errorprone | error |
| AL409 | TestMethodsMustBeInTestClasses | errorprone | error |
| AL410 | ApexCSRF | errorprone | error |
| AL501 | OperationWithLimitsInLoop | performance | error |
| AL502 | AvoidDebugStatements | performance | info |
| AL503 | EagerlyLoadedDescribeSObjectResult | performance | warning |
| AL504 | AvoidNonRestrictiveQueries | performance | warning |
| AL601 | ApexSOQLInjection | security | error |
| AL602 | ApexSharingViolations | security | error |
| AL603 | ApexInsecureEndpoint | security | error |
| AL604 | ApexSuggestUsingNamedCred | security | warning |
| AL605 | ApexBadCrypto | security | error |
| AL606 | ApexDangerousMethods | security | error |
| AL607 | ApexCRUDViolation | security | error |

Known differences from PMD:

- `ApexAssertionsShouldIncludeMessage` also flags `System.Assert.x(...)` calls, which are the same methods as `Assert.x(...)`; PMD only matches the `Assert.x` spelling.
- `OperationWithLimitsInLoop` also flags `EventBus.publish`, which counts against the DML statement limit.
- `UnusedLocalVariable` treats a `:name` bind in any string literal in scope as a use, since dynamic SOQL often reaches `Database.query` through `String.format`, `+=` or a query builder. PMD only counts binds in literals passed directly to `Database.query`, `getQueryLocator` or `countQuery`. It also counts `this.name` as using a local `name`; aplint doesn't.
- `ApexCRUDViolation` does not support PMD's `<operation>AuthMethodPattern` properties for custom authorization methods yet.
- `ApexBadCrypto` resolves a key or IV variable in scope; PMD matches it by name anywhere in the class, so it also flags a parameter that shares a name with a hardcoded field.
- `CognitiveComplexity` reports `highest 0` for a class with no methods of its own, where PMD prints `highest -2147483648`.
- `AvoidLogicInTrigger` flags loops, SOQL/SOSL and DML in a trigger body; delegating to a handler, including inside `if (Trigger.isBefore)`, is allowed.

The comparison workflow reports the rest, rule by rule.

## Performance and parity

- [`bench.yml`](.github/workflows/bench.yml): CodSpeed CPU-simulation benchmarks (`benches/lint.rs`) on every PR, compared with `main`.
- [`compare.yml`](.github/workflows/compare.yml): runs aplint and PMD (restricted to the rules aplint implements) on the projects in [`scripts/corpus.txt`](scripts/corpus.txt) and reports wall time (hyperfine), peak memory and per-rule agreement in the job summary. Run it locally with `scripts/compare.sh` (needs Java 17+, hyperfine and python3).

## Roadmap

- [ ] More PMD Apex rules: `ApexOpenRedirect`, `ApexXSSFromURLParam`, `ApexXSSFromEscapeFalse`, `ApexDoc`, `FieldNamingConventions`, ...
- [x] `aplint.toml` config file (rule selection, excludes, per-file ignores, rule options)
- [x] SARIF output for GitHub code scanning
- [x] Scope a run to the Apex classes and triggers listed in a `package.xml` manifest (for example one generated by sfdx-git-delta), for PR-focused scans
- [ ] Performance comparison with PMD in this README (honest, including any rule or project where aplint is slower), from the `compare.yml` results on `main`
- [ ] `--fix` for autofixable rules
- [ ] npm distribution via napi-rs plus a Salesforce CLI plugin wrapper
- [ ] LSP / VS Code extension

## Contributing

See [CONTRIBUTING.md](CONTRIBUTING.md).

## License

MIT
