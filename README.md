# aplint

[![Crates.io](https://img.shields.io/crates/v/aplint.svg)](https://crates.io/crates/aplint)
[![CI](https://github.com/mcarvin8/aplint/workflows/CI/badge.svg)](https://github.com/mcarvin8/aplint/actions)
[![codecov](https://codecov.io/gh/mcarvin8/aplint/graph/badge.svg)](https://codecov.io/gh/mcarvin8/aplint)
[![CodSpeed Badge](https://img.shields.io/endpoint?url=https://codspeed.io/badge.json)](https://codspeed.io/mcarvin8/aplint)

An extremely fast Salesforce Apex and Flow linter, written in Rust.

**Website: <https://mcarvin8.github.io/aplint/>**: [rules](https://mcarvin8.github.io/aplint/rules/) and [benchmarks](https://mcarvin8.github.io/aplint/benchmarks/) of the latest release.

- **No Java, no Python.** A single native binary. No JDK, PMD install, Python or Code Analyzer setup.
- **Fast.** Parses with [tree-sitter-sfapex](https://github.com/aheber/tree-sitter-sfapex), shares a tree walk across rules, and lints files in parallel. It is many times faster than PMD and Code Analyzer's Flow Scanner on real projects; the [benchmarks page](https://mcarvin8.github.io/aplint/benchmarks/) measures each release against the latest version of both.
- **PMD-compatible.** Each PMD-compatible Apex rule has the same name as the PMD Apex rule it mirrors, and PMD's `@SuppressWarnings('PMD.<Rule>')` and `// NOPMD` suppressions work unchanged. The [Compare with PMD](.github/workflows/compare.yml) workflow measures speed and per-rule parity against PMD on real projects.
- **Flows too.** Every rule of [Code Analyzer's Flow Scanner](https://developer.salesforce.com/docs/platform/salesforce-code-analyzer/guide/rules-flow.html), by the same names and without its Python runtime, including its dataflow rules, followed across subflows. [Lightning Flow Scanner](https://github.com/Flow-Scanner/lightning-flow-scanner) rule names select the matching rule.

## Installation

```sh
cargo install aplint
```

Prebuilt binaries for macOS, Linux and Windows are attached to each [GitHub release](https://github.com/mcarvin8/aplint/releases).

### Node.js and npm

aplint is also available as [@mcarvin/aplint](https://www.npmjs.com/package/@mcarvin/aplint),
with native Rust bindings, a standalone CLI and a programmatic Node.js API.

Requires Node.js 22.22.1 or later.

```bash
npm install --save-dev @mcarvin/aplint
```

```bash
npx aplint check force-app
npx aplint check . --select flow
npx aplint check . --select regex
```

The npm package uses the same Rust linting engine and supports the same rules,
configuration files, suppressions and output formats as the native CLI.

The Node CLI runs standalone to minimize startup overhead, loading the Rust engine
directly without initializing Salesforce CLI or its plugins. This makes it suitable
for pre-commit hooks, editor integrations and CI pipelines. No Java, Python,
Salesforce CLI or authenticated Salesforce org is required.

See [aplint-node](https://github.com/mcarvin8/aplint-node) for the programmatic API,
supported platforms and installation details, and the
[Node CLI benchmarks](https://mcarvin8.github.io/aplint/node/) for performance
comparisons against Salesforce Code Analyzer.

## Usage

```sh
aplint check force-app                 # run all rules, including text checks (respects .gitignore)
aplint check force-app --select regex  # only Code Analyzer Regex rules
aplint check force-app --ignore regex  # only Apex and Flow engines
aplint check . --select flow           # only flow rules
aplint check . --select security       # a category
aplint check . --select AL5,AL401      # a code prefix and a single rule
aplint check . --ignore AvoidDebugStatements
aplint check . --format json           # machine-readable output
aplint check . --format github         # GitHub Actions annotations
aplint check . --format sarif          # SARIF 2.1.0, for GitHub code scanning
aplint check . --stats                 # timing
aplint check force-app --manifest package.xml  # only the classes, triggers and flows in a manifest
aplint rules                           # list rules
aplint rules --format pmd-ruleset      # the equivalent PMD ruleset XML
```

Selectors (`--select`, `--ignore`) accept a rule code (`AL401`), a code prefix (`AL4`), a rule name (`EmptyCatchBlock`, or for flow rules a Lightning Flow Scanner name such as `MissingFaultPath` or `missing-fault-path`), a category (`errorprone`) or `ALL`.

The exit code is `1` when any issue is found (`--exit-zero` turns that off), so you can use it directly as a CI gate.

### Fail CI only on new findings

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

### Linting only what a pull request changes

`--manifest` limits a run to the `ApexClass`, `ApexTrigger` and `Flow` members of a `package.xml` (`*` means all of that type; other metadata types are ignored). Repeat it to combine manifests. With [sfdx-git-delta](https://github.com/scolladon/sfdx-git-delta), a pull request's checks can lint just the classes, triggers and flows it changes:

```sh
sf sgd source delta --from origin/main --to HEAD --output-dir changes
aplint check force-app --manifest changes/package/package.xml
```

Pass the deployment manifest, not `destructiveChanges.xml`: deleted files have nothing to lint. A manifest with no Apex or Flow members lints nothing and exits `0`, so a pull request that changes no Apex passes. A member with no matching file under the given paths prints a warning, not an error.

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

Run aplint from the repository root so file paths in the SARIF log are relative to it. Each rule links to PMD's documentation for the rule (Flow and Regex rules link to Code Analyzer).

### Migrate an existing configuration

Preview a [PMD ruleset](https://docs.pmd-code.org/latest/pmd_userdocs_making_rulesets.html) or [Salesforce Code Analyzer configuration](https://developer.salesforce.com/docs/platform/salesforce-code-analyzer/guide/config-custom) as TOML. Use one input at a time.

```sh
aplint migrate ruleset.xml
aplint migrate code-analyzer.yml --output aplint.toml
aplint rules --config aplint.toml
```

The command validates the generated TOML and sends warnings to stderr. Without `--output`, it prints TOML to stdout. With `--output` (or `-o`), it creates a new file and refuses to overwrite an existing one. If you already have an `aplint.toml`, write to a separate path and merge the settings you want. Migration fails if no supported settings remain.

- **PMD XML** produces an explicit `select` list from individual Apex rule references, Apex categories and `sfca/rulesets/AppExchange_apex.xml`. Category exclusions apply to that reference. Supported properties and explicit priorities become rule options. External rulesets, custom Java rules and PMD file filter expressions require manual review.
- **Code Analyzer YAML** applies overrides to aplint's default rule set. Review the resulting selection because aplint enables all rules by default. The importer handles disabled PMD, Flow and Regex engines, disabled rules, severity overrides and `ignores.files`. Single-rule suppressions with an explicit `max_suppressed_violations: null` become per-file ignores. Capped suppressions, tags and other engines are skipped. Check paths relative to the new config directory.
- **Custom Regex rules** under `engines.regex.custom_rules` can use JavaScript `/pattern/g` with optional `i`, `m`, `s` and `u` flags. File extensions become globs. The violation message defaults to the description. Check Unicode and extension case behavior after conversion. Rules with `regex_ignore`, unsupported flags or patterns that fail Rust validation are skipped.

The importer groups five input levels into three aplint severities.

| PMD priority or Code Analyzer level | Code Analyzer name | aplint |
|---|---|---|
| 1, 2 | Critical, High | `error` |
| 3 | Moderate | `warning` |
| 4, 5 | Low, Info | `info` |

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

# Override any rule by name or code. Valid levels are error, warning and info.
[rules.EmptyCatchBlock]
severity = "error"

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

# Naming patterns are regexes the whole name must match, as in PMD.
[rules.FieldNamingConventions]
enumConstantPattern = "[A-Z][A-Z0-9_]*"
constantPattern = "[A-Z][A-Z0-9_]*"
finalPattern = "[a-z][a-zA-Z0-9]*"
staticPattern = "[a-z][a-zA-Z0-9]*"
instancePattern = "[a-z][a-zA-Z0-9]*"

[rules.FormalParameterNamingConventions]
finalMethodParameterPattern = "[a-z][a-zA-Z0-9]*"
methodParameterPattern = "[a-z][a-zA-Z0-9]*"

[rules.LocalVariableNamingConventions]
finalLocalPattern = "[a-z][a-zA-Z0-9]*"
localPattern = "[a-z][a-zA-Z0-9]*"

[rules.PropertyNamingConventions]
staticPattern = "[a-z][a-zA-Z0-9]*"
instancePattern = "[a-z][a-zA-Z0-9]*"

[rules.EmptyStatementBlock]
reportEmptyPrivateNoArgConstructor = true
reportEmptyVirtualMethod = true

[rules.ExcessivePublicCount]
minimum = 20

[rules.TooManyFields]
maxfields = 15

[rules.NcssCount]
methodReportLevel = 40
classReportLevel = 500

[rules.ApexDoc]
reportPrivate = false
reportProtected = false
reportMissingDescription = true
reportProperty = true
```

Set `severity` in a rule's table alongside any other options. Use the rule name or full code once per override. The setting changes the reported level in JSON, GitHub annotations and SARIF. All findings still count toward the exit code. Use `ignore` to disable a rule.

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

## Rust library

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

## Rules

Select the 13 Salesforce [AppExchange Apex rules](https://developer.salesforce.com/docs/platform/salesforce-code-analyzer/guide/rules-pmd-appexchange.html) with `appexchange` or `AL0`. They run by default and are excluded from standalone PMD ruleset exports.

Codes encode PMD's category: `AL1xx` best practices, `AL2xx` code style, `AL3xx` design, `AL4xx` error prone, `AL5xx` performance, `AL6xx` security, `AL8xx` documentation. `AL7xx` are [flow rules](#flow-rules) and `AL9xx` are [Regex rules](#regex-rules). The [rules page](https://mcarvin8.github.io/aplint/rules/) lists them with search and each rule's agreement with PMD or Flow Scanner. Thresholds match PMD's defaults (for example `CyclomaticComplexity` at 10, `ExcessiveParameterList` at 4, `AvoidDeeplyNestedIfStmts` at depth 3).

| Code | Rule (= PMD rule) | Category | Severity |
|------|-------------------|----------|----------|
| AL001 | AvoidChangeProtectionUnprotected | appexchange | error |
| AL002 | AvoidGetInstanceWithTaint | appexchange | warning |
| AL003 | AvoidGlobalInstallUninstallHandlers | appexchange | error |
| AL004 | AvoidHardcodedCredentialsInFieldDecls | appexchange | warning |
| AL005 | AvoidHardcodedCredentialsInHttpHeader | appexchange | warning |
| AL006 | AvoidHardcodedCredentialsInSetPassword | appexchange | error |
| AL007 | AvoidHardcodedCredentialsInVarAssign | appexchange | warning |
| AL008 | AvoidHardcodedCredentialsInVarDecls | appexchange | warning |
| AL009 | AvoidInvalidCrudContentDistribution | appexchange | warning |
| AL010 | AvoidSecurityEnforcedOldApiVersion | appexchange | warning |
| AL011 | AvoidUnauthorizedApiSessionIdInApex | appexchange | warning |
| AL012 | AvoidUnauthorizedGetSessionIdInApex | appexchange | warning |
| AL013 | AvoidUnsafePasswordManagementUse | appexchange | error |
| AL101 | ApexUnitTestClassShouldHaveAsserts | bestpractices | warning |
| AL102 | ApexAssertionsShouldIncludeMessage | bestpractices | info |
| AL103 | ApexUnitTestMethodShouldHaveIsTestAnnotation | bestpractices | warning |
| AL104 | ApexUnitTestShouldNotUseSeeAllDataTrue | bestpractices | warning |
| AL105 | AvoidGlobalModifier | bestpractices | warning |
| AL106 | AvoidLogicInTrigger | bestpractices | warning |
| AL107 | DebugsShouldUseLoggingLevel | bestpractices | info |
| AL108 | UnusedLocalVariable | bestpractices | warning |
| AL109 | ApexUnitTestClassShouldHaveRunAs | bestpractices | warning |
| AL110 | ApexUnitTestClassShouldHaveRunRelevantTestsAnnotation | bestpractices | info |
| AL111 | AvoidFutureAnnotation | bestpractices | info |
| AL112 | QueueableWithoutFinalizer | bestpractices | info |
| AL201 | ClassNamingConventions | codestyle | info |
| AL202 | MethodNamingConventions | codestyle | info |
| AL203 | IfStmtsMustUseBraces | codestyle | info |
| AL204 | IfElseStmtsMustUseBraces | codestyle | info |
| AL205 | ForLoopsMustUseBraces | codestyle | info |
| AL206 | WhileLoopsMustUseBraces | codestyle | info |
| AL207 | OneDeclarationPerLine | codestyle | info |
| AL208 | FieldNamingConventions | codestyle | info |
| AL209 | FormalParameterNamingConventions | codestyle | info |
| AL210 | LocalVariableNamingConventions | codestyle | info |
| AL211 | PropertyNamingConventions | codestyle | info |
| AL212 | AnnotationsNamingConventions | codestyle | info |
| AL213 | FieldDeclarationsShouldBeAtStart | codestyle | info |
| AL301 | AvoidDeeplyNestedIfStmts | design | warning |
| AL302 | ExcessiveParameterList | design | info |
| AL303 | CyclomaticComplexity | design | warning |
| AL304 | CognitiveComplexity | design | warning |
| AL305 | StdCyclomaticComplexity | design | warning |
| AL306 | AvoidBooleanMethodParameters | design | info |
| AL307 | ExcessivePublicCount | design | info |
| AL308 | TooManyFields | design | info |
| AL309 | NcssCount | design | warning |
| AL310 | UnusedMethod | design | warning |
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
| AL411 | AvoidNonExistentAnnotations | errorprone | warning |
| AL412 | AvoidStatefulDatabaseResult | errorprone | error |
| AL413 | EmptyStatementBlock | errorprone | warning |
| AL414 | InaccessibleAuraEnabledGetter | errorprone | warning |
| AL415 | InvocableClassNoArgConstructor | errorprone | error |
| AL416 | TypeShadowsBuiltInNamespace | errorprone | warning |
| AL417 | AvoidInterfaceAsMapKey | errorprone | warning |
| AL501 | OperationWithLimitsInLoop | performance | error |
| AL502 | AvoidDebugStatements | performance | info |
| AL503 | EagerlyLoadedDescribeSObjectResult | performance | warning |
| AL504 | AvoidNonRestrictiveQueries | performance | warning |
| AL505 | OperationWithHighCostInLoop | performance | warning |
| AL601 | ApexSOQLInjection | security | error |
| AL602 | ApexSharingViolations | security | error |
| AL603 | ApexInsecureEndpoint | security | error |
| AL604 | ApexSuggestUsingNamedCred | security | warning |
| AL605 | ApexBadCrypto | security | error |
| AL606 | ApexDangerousMethods | security | error |
| AL607 | ApexCRUDViolation | security | error |
| AL608 | ApexXSSFromEscapeFalse | security | error |
| AL609 | ApexOpenRedirect | security | error |
| AL610 | ApexXSSFromURLParam | security | error |
| AL801 | ApexDoc | documentation | info |

### Project-wide Apex rules

For `UnusedMethod` and `AvoidInterfaceAsMapKey`, aplint looks up the nearest `sfdx-project.json` for each Apex input and indexes Apex files in its `packageDirectories`. No environment variable or Apex Language Server is required. Even when checking one file or using `--manifest`, sibling packages supply references without adding diagnostics outside the requested scope. Without a project file, pass all related sources together. Library callers can use `Linter::set_apex` before linting individual files. In a single class without a project index, internal calls and field reads alone do not trigger unused public method warnings.

If your project references managed packages whose source is unavailable, declare their namespaces in `sfdx-project.json`. For example, a dependency with namespace `aa` can supply `aa__Thing__c` or `aa.Service`.

```json
{
  "packageDirectories": [{ "path": "force-app", "default": true }],
  "plugins": {
    "dependencies": [{ "namespace": "aa" }]
  }
}
```

With Salesforce package directories configured, `UnusedMethod` checks the indexed packages. It skips a class if it references a namespaced custom object type that has neither local metadata nor a declared dependency. Methods taking an external package type as a parameter are treated as used, including collection parameters. Other rules still check the requested files.

`AvoidInterfaceAsMapKey` follows inheritance by simple type name. Names shared by different namespaces or outer classes can collide. Both rules share one index per run, so check unrelated projects separately.

#### Reviewing `UnusedMethod` findings

A test-only call does not count as production use. aplint follows inheritance, interface implementations and chained calls. When several overloads match the known argument types equally well, aplint treats each as potentially used.

- **Intentional difference from PMD.** Apex Language Server can withhold unused-method findings for a whole class when it encounters a semantic error. aplint keeps checking other methods when it cannot resolve a call such as `ExternalLogger.log()`. An unresolved call alone does not trigger the missing-object rule described above.
- **Resolution limits.** Incomplete type information can make aplint miss a caller or credit a call to the wrong overload or override. Check dynamic calls, inherited methods and similarly named nested types before removing code.

The CLI skips member checks on controllers and extensions referenced by Visualforce pages and components in Salesforce packages. Like PMD, aplint can flag an unused constructor parameter on the declaration line. For unused properties, each accessor starting on the declaration line can produce a finding. The property check skips classes without methods because deserialization can populate their fields.

### Other known differences from PMD

- AppExchange rule `AvoidUnauthorizedGetSessionIdInApex` also reports session ID calls nested inside other calls, such as `request.setHeader('Authorization', 'Bearer ' + UserInfo.getSessionId())`. Code Analyzer 5.17.0 skips some nested calls.

- `ApexAssertionsShouldIncludeMessage` also flags `System.Assert.x(...)` calls, which are the same methods as `Assert.x(...)`; PMD only matches the `Assert.x` spelling.
- `OperationWithLimitsInLoop` also flags `EventBus.publish`, which counts against the DML statement limit.
- `UnusedLocalVariable` treats a `:name` bind in any string literal in scope as a use, since dynamic SOQL often reaches `Database.query` through `String.format`, `+=` or a query builder. PMD only counts binds in literals passed directly to `Database.query`, `getQueryLocator` or `countQuery`. It also counts `this.name` as using a local `name`; aplint doesn't.
- `ApexCRUDViolation` does not support PMD's `<operation>AuthMethodPattern` properties for custom authorization methods yet.
- `ApexBadCrypto` resolves a key or IV variable in scope; PMD matches it by name anywhere in the class, so it also flags a parameter that shares a name with a hardcoded field.
- `CognitiveComplexity` reports `highest 0` for a class with no methods of its own, where PMD prints `highest -2147483648`.
- `AvoidLogicInTrigger` flags loops, SOQL/SOSL and DML in a trigger body; delegating to a handler, including inside `if (Trigger.isBefore)`, is allowed.

The comparison workflow reports the rest, rule by rule.

### Flow rules

Flow rules check `.flow-meta.xml` files (and `.flow` files in Metadata API format). Each has the name of the Code Analyzer Flow Scanner rule it mirrors and Code Analyzer's severity (Critical and High are errors, Moderate warnings, Low info). Lightning Flow Scanner's names and ids for the same check select it too.

| Code | Rule (= Code Analyzer rule) | Lightning Flow Scanner | Severity |
|------|-----------------------------|------------------------|----------|
| AL701 | CyclicSubflow | | warning |
| AL702 | DbInLoop | DMLStatementInLoop (`dml-in-loop`), SOQLQueryInLoop (`soql-in-loop`) | error |
| AL703 | DefaultCopy | CopyAPIName (`unclear-api-naming`) | warning |
| AL704 | HardcodedId | HardcodedId (`hardcoded-id`) | warning |
| AL705 | MissingDescription | FlowDescription (`missing-flow-description`), MissingMetadataDescription (`missing-metadata-description`) | info |
| AL706 | MissingFaultHandler | MissingFaultPath (`missing-fault-path`) | error |
| AL707 | MissingNextValueConnector | | error |
| AL708 | PreventPassingUserDataIntoElementWithSharing | | warning |
| AL709 | PreventPassingUserDataIntoElementWithoutSharing | | error |
| AL710 | SameRecordUpdate | RecursiveAfterUpdate (`recursive-record-update`) | warning |
| AL711 | TriggerCallout | | error |
| AL712 | TriggerEntryCriteria | MissingFilterRecordTrigger (`missing-record-trigger-filter`) | error |
| AL713 | TriggerWaitEvent | | error |
| AL714 | UnreachableElement | UnconnectedElement (`unreachable-element`) | info |
| AL715 | UnusedResource | UnusedVariable (`unused-variable`) | warning |

`DbInLoop`, `UnreachableElement` and `TriggerCallout` follow connectors the way Flow Scanner's crawler does: a database element is "in a loop" when the crawl reaches it inside a loop body, but not on a fault path taken there.

`CyclicSubflow` follows subflow elements into the other flows aplint checks (a subflow resolves to the flow file of that name in the same folder) and reports the subflow element that calls a flow already on the call stack, replaying Flow Scanner's walk from every flow. Calls to namespaced flows (`ns__Name`) aren't followed. On randomly generated subflow graphs it reports the same elements as Flow Scanner, including the calls Flow Scanner skips: the step right after a subflow returns, and repeat calls to a flow with output variables (aplint compares the input assignments where Flow Scanner compares input dataflows).

`PreventPassingUserDataIntoElementWithSharing`, `PreventPassingUserDataIntoElementWithoutSharing` and `SameRecordUpdate` port Flow Scanner's dataflow analysis: they follow values through assignments, formulas, text templates, loops, lookups and element outputs along the crawl. The first two report a database element (get, create, update or delete records) whose filters or values come from a screen input field or an input variable, in a flow running in system mode with or without sharing (record-triggered flows always run without sharing). `SameRecordUpdate` reports an update, in an after-save record-triggered flow, of the triggering record (by `Id` from `$Record`) on the trigger's object. They also follow subflows the way `CyclicSubflow` resolves them: values passed in a subflow's input assignments reach its elements, which are reported in the subflow's file (with the caller's input sources, and the caller's sharing unless the subflow sets its own system mode), and the subflow's output variables come back to the caller.

On the projects in [`scripts/flow-corpus.txt`](scripts/flow-corpus.txt) and 560 generated subflow flows, these rules report the same elements as Code Analyzer's Flow Scanner (code-analyzer-flow-engine 0.42.0), checked by the Flow Scanner job in [`compare.yml`](.github/workflows/compare.yml) (see [Performance and parity](#performance-and-parity)). Like Flow Scanner, aplint skips a flow with no label or no start element. Differences:

- Findings are reported at the element's start tag, with its real column; Code Analyzer always reports column 1.
- Flow Scanner reports some flows' findings twice (once per run that reaches them as a subflow); aplint reports each once.
- Flow Scanner fails on some Orchestrator flows and reports nothing at all for them; aplint still runs its element checks (descriptions, hardcoded ids, fault paths, ...) on them. Its connector-based rules (`DbInLoop`, `UnreachableElement`, `TriggerCallout`), like Flow Scanner's, report nothing when they can't build the flow's connector graph.
- `UnusedResource` counts `{!merge fields}` in `<stringValue>` and formula `<expression>` elements as uses. Flow Scanner means to (a missing comma in its list of tags drops them), so it reports resources used only there as unused.
- `TriggerWaitEvent` and `TriggerCallout` check the triggered flow itself; Flow Scanner also follows its subflows and reports waits and callouts there.
- Flow Scanner isn't fully deterministic: a few of its results change with the folder a project is in or the rules run. aplint's are the same every run. [`scripts/flow-parity-known.txt`](scripts/flow-parity-known.txt) lists the cases seen.

Comment suppressions don't apply to flows; use `ignore` or `per-file-ignores` in `aplint.toml`.

### Regex rules

All six built-in [Salesforce Code Analyzer Regex rules](https://developer.salesforce.com/docs/platform/salesforce-code-analyzer/guide/rules-regex.html) run in Rust. Select them with `--select regex`, `--select AL9`, or their individual names. They check source text, including comments and string literals.

| Code | Rule | Files | Severity |
|------|------|-------|----------|
| AL901 | NoTrailingWhitespace | Apex | info |
| AL902 | NoMixedIndentation | Apex | warning |
| AL903 | AvoidTermsWithImplicitBias | All text | info |
| AL904 | AvoidOldSalesforceApiVersions | XML | error |
| AL905 | AvoidGetHeapSizeInLoop | Apex | error |
| AL906 | MinVersionForAbstractVirtualClassesWithPrivateMethod | Apex with companion metadata | error |

With all rules enabled, directory scans now include text files such as Markdown and JavaScript. Use `exclude` for generated or vendored files, or `--ignore AL903` to limit discovery to Apex, flows and XML. The manifest filter still limits findings to the selected classes, triggers and flows.

AL904 flags API versions at or below the Salesforce release from three years ago, using Code Analyzer's seasonal cutoff. It also checks `.flow-meta.xml`. AL906 looks for a private method in a virtual or abstract class and checks the adjacent `-meta.xml` for an API version below 61.0. Missing metadata skips AL906.

### Custom Regex rules

Add one `[[regex]]` table per project rule in `aplint.toml`. For example, flag hardcoded Salesforce org URLs in Apex and JavaScript.

```toml
[[regex]]
name = "HardcodedOrgDomain"
pattern = '(?i)https://[a-z0-9-]+\.my\.salesforce\.com\b'
files = ["*.cls", "*.trigger", "force-app/**/*.js"]
message = "Use a named credential or resolve the org URL at runtime."
severity = "error"
```

- The name is the diagnostic and SARIF rule ID. Start with an ASCII letter and use letters, digits, underscores or hyphens. Names must be unique ignoring case. Built-in selectors and the `AL` followed by a digit namespace are reserved.
- `files` uses the same config-relative globs as `exclude`. The scanner matches the entire text of each matching file, including comments and strings. Each non-overlapping match produces a finding at its start.
- Use [Rust regex syntax](https://docs.rs/regex/latest/regex/#syntax). Single-quoted TOML strings preserve backslashes. Use `(?i)` for case-insensitive matching and `(?m)` for line anchors. Lookaround and backreferences are unsupported.
- Supply a single-line message. Severity defaults to `warning` and also accepts `error` or `info`.
- Select or ignore a rule by name, including in `per-file-ignores`. The `regex` and `ALL` selectors include custom rules. `AL9` selects built-in Regex rules only. Apex comment suppressions work by name.

```sh
aplint rules --select regex
aplint check . --select HardcodedOrgDomain
```

Rust callers can use `Workspace::lint` for filesystem scans, `Workspace::linter` for source text, and `Workspace::custom_rules` for the selected custom rules. Use `sarif::workspace_report` to include their descriptors. Diagnostic `code` and `rule` fields now use `Cow<'static, str>` so built-in IDs stay borrowed and custom IDs can be owned.

### Comparing built-in Regex rules

To compare rule names and start locations with Code Analyzer locally, install Node.js and ripgrep, then run the following from the repository root. The reference engine is only used by this comparison.

```sh
cargo build
npm install --prefix target/regex-ref --ignore-scripts @salesforce/code-analyzer-regex-engine@0.41.0
node scripts/compare-regex.cjs path/to/project
```

For the full [benchmark corpus](scripts/corpus.txt), run `cargo build --release` and `node scripts/benchmark-regex.cjs` with the same dependencies and Git. The script clones missing projects and writes `target/compare-regex-out/summary.md`, timing samples and findings. Set `RUNS` to change the five timed runs per tool (minimum two). Linux requires GNU time for peak memory.

Each measurement starts a fresh process and includes discovery and JSON output. The reference uses Node.js and ripgrep to run Salesforce's Regex engine directly. One warmup precedes the timed runs, which alternate tool order. Startup costs can dominate small projects. The comparison reports differences without imposing a performance threshold.

## Performance and parity

The comparison script adds the five managed-package namespaces used by NPSP (`npe01`, `npo02`, `npe03`, `npe4`, `npe5`) to the temporary checkout for both tools.

The [benchmarks page](https://mcarvin8.github.io/aplint/benchmarks/) runs the latest release against the latest PMD (limited to the rules aplint implements) and the latest Code Analyzer Flow Scanner after each release and weekly, on GitHub-hosted `ubuntu-latest` runners, and keeps every run: wall time (hyperfine), peak memory and per-rule agreement on the projects in [`scripts/corpus.txt`](scripts/corpus.txt) and [`scripts/flow-corpus.txt`](scripts/flow-corpus.txt). Flow Scanner runs directly as `python -m flow_scanner`, without the `sf code-analyzer` CLI around it.

What explains the numbers:

- Part of PMD's time on small projects is JVM startup, so the gap narrows on the largest project (NPSP, about 1,000 classes).
- Earlier Apex benchmarks predate the project-wide rules. Findings agreed with PMD except for `ApexAssertionsShouldIncludeMessage` (aplint also checks `System.Assert` calls) and `UnusedLocalVariable`; see [known differences](#rules).
- Flow Scanner's startup (Python and its imports) is about 0.1 s of its time on each project. On the generated subflow projects, Flow Scanner runs every flow again each time a subflow calls it, while aplint crawls each flow once.
- Flow findings are the same apart from the differences listed under [Flow rules](#flow-rules). The rules that follow connectors (`DbInLoop`, `UnreachableElement`) are the costly part: like Flow Scanner's, their crawl keeps each path's history, so its time grows faster than the flow on long connected flows (about 43 ms for a 600-element chain). That doesn't show on real flows.

### Continuous checks

- [`pages.yml`](.github/workflows/pages.yml): runs the same comparisons as `compare.yml` with the latest release's Linux binary (not a build of `main`), the latest PMD, Flow Scanner and Regex engines, after each release and weekly, and adds the result to the [benchmarks page](https://mcarvin8.github.io/aplint/benchmarks/) (the `gh-pages` branch).
- [`bench.yml`](.github/workflows/bench.yml): CodSpeed CPU-simulation benchmarks (`benches/lint.rs`) on every PR, compared with `main`.
- [`compare.yml`](.github/workflows/compare.yml) runs only the comparisons affected by script or AppExchange fixture changes in a pull request. Changes to `scripts/corpus.txt` run PMD, AppExchange, and Regex. Manual runs can select any engine or all four. The PMD job runs aplint (upstream PMD rules) and PMD (restricted to the rules aplint implements) on the projects in [`scripts/corpus.txt`](scripts/corpus.txt) and reports wall time (hyperfine), peak memory and per-rule agreement in the job summary. Run it locally with `scripts/compare.sh` (needs Java 17+, hyperfine and python3). A second job does the same for the flow rules against Code Analyzer's Flow Scanner, on the projects in [`scripts/flow-corpus.txt`](scripts/flow-corpus.txt) and generated subflow projects; run it locally with `scripts/compare-flows.sh` (needs python3, npm and hyperfine). A third job measures [Regex rules](#regex-rules) on the Apex corpus and compares findings by rule, file, line and column.
- The `appexchange` job runs the bundled AppExchange Apex rules directly through PMD using JDK 21. It checks that both tools detect all 13 rules on fixtures, then measures the five Apex projects (only `force-app` for NPSP). Fixtures do not contribute to project agreement. Exact matches preserve duplicate counts and require the same rule, relative file and line. The `compare-appexchange` artifact includes sample times, Linux peak RSS, project revisions, excluded parse failures and unmatched locations. Differences are informational.

To run the AppExchange comparison locally with Python 3.10+, npm and JDK 21:

```bash
cargo build --release --locked
npm install --prefix target/appexchange-ref --ignore-scripts @salesforce/code-analyzer-pmd-engine@0.48.0
ENGINE=target/appexchange-ref/node_modules/@salesforce/code-analyzer-pmd-engine python3 scripts/compare_appexchange.py
```

Set `RUNS` to change the five repetitions, `CORPUS` to reuse existing Git checkouts, or `OUT` to change the default `target/appexchange/out` directory.


## Roadmap

- [x] More PMD Apex rules: `UnusedMethod`, `AvoidInterfaceAsMapKey`
- [x] `aplint.toml` config file (rule selection, excludes, per-file ignores, rule options)
- [x] SARIF output for GitHub code scanning
- [x] Code Analyzer's dataflow flow rules (`SameRecordUpdate`, `PreventPassingUserData...`)
- [x] Dataflow through subflows
- [x] Scope a run to the Apex classes and triggers listed in a `package.xml` manifest (for example one generated by sfdx-git-delta), for PR-focused scans
- [x] Performance comparisons with PMD and Code Analyzer's Flow Scanner and Regex engines in CI
- [x] All six built-in Salesforce Code Analyzer Regex rules

### Distribution and editor support

- [x] Publish an [npm package](https://www.npmjs.com/package/@mcarvin/aplint) with native binaries, Node.js bindings and a standalone CLI
- [ ] Add [safe autofixes](docs/fixability.md) with `--fix` and previews with `--diff`, with explicit opt-in for unsafe fixes
- [ ] Provide an LSP server and VS Code extension with diagnostics and quick fixes

### Configuration and CI

- [x] Support custom Regex rules in `aplint.toml` with file patterns, messages and severity
- [x] Allow per-rule severity overrides
- [x] Import supported settings from PMD `ruleset.xml` and `code-analyzer.yml`
- [x] Baseline existing findings so CI can fail on new violations
- [ ] Cache unchanged files and invalidate dependent classes and subflows when their inputs change

### Rule coverage

- [ ] Port the remaining Lightning Flow Scanner rules
- [ ] Add Salesforce-specific JavaScript and TypeScript checks for Lightning Web Components
- [ ] Add Salesforce-specific JavaScript checks for Aura components
- [ ] Check Salesforce metadata and references across components, including permissions, package dependencies and Flow calls to Apex
- [ ] Investigate which Salesforce Graph Engine dataflow checks can run natively

## Contributing

See [CONTRIBUTING.md](CONTRIBUTING.md).

## License

MIT
