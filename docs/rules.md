# Rules and selectors

Search the [interactive catalog](https://mcarvin8.github.io/aplint/rules/) for rule names, default severity and measured agreement. To inspect the installed version and any configured custom rules, run `aplint rules`.

## Select rules

Selectors (`--select`, `--ignore`) accept a rule code (`AL401`), a code prefix (`AL4`), a rule name (`EmptyCatchBlock`, or for flow rules a Lightning Flow Scanner name such as `MissingFaultPath` or `missing-fault-path`), a category (`errorprone`) or `ALL`.

```sh
aplint rules --isolated --format json
aplint rules --format pmd-ruleset > ruleset.xml
aplint check force-app --select security,AL401
aplint check force-app --ignore AvoidDebugStatements
aplint check force-app --select appexchange
aplint check force-app --select flow,regex
```

## Apex rules

Select the 13 Salesforce [AppExchange Apex rules](https://developer.salesforce.com/docs/platform/salesforce-code-analyzer/guide/rules-pmd-appexchange.html) with `appexchange` or `AL0`. They run by default and are excluded from standalone PMD ruleset exports.

Codes encode PMD's category: `AL1xx` best practices, `AL2xx` code style, `AL3xx` design, `AL4xx` error prone, `AL5xx` performance, `AL6xx` security, `AL8xx` documentation. `AL7xx` are [flow rules](#flow-rules) and `AL9xx` are [Regex rules](#regex-rules). The [rules page](https://mcarvin8.github.io/aplint/rules/) lists them with search and each rule's agreement with PMD or Flow Scanner. Thresholds match PMD's defaults (for example `CyclomaticComplexity` at 10, `ExcessiveParameterList` at 4, `AvoidDeeplyNestedIfStmts` at depth 3).

See [project-wide Apex rules](compatibility.md#project-wide-apex-rules) for managed package dependencies and method resolution.

## Flow rules

Flow rules check `.flow-meta.xml` files (and `.flow` files in Metadata API format). Each has the name of the Code Analyzer Flow Scanner rule it mirrors and Code Analyzer's severity (Critical and High are errors, Moderate warnings, Low info). Lightning Flow Scanner's names and ids for the same check select it too.

Use `aplint rules --select flow --format json` to inspect aliases. See [Flow compatibility](compatibility.md#flow-rules) for subflow analysis and known differences.

## LWC JavaScript

Run `aplint check force-app --select lwc` to check static imports in
`lwc/<bundle>/*.js`, including helper modules. Use `LightningComponentBundle` members
in a manifest to select bundles by directory name. Nested Jest tests, Aura scripts,
TypeScript, dynamic imports and re-exports are outside these checks. Parsing malformed
modules is best effort. All four rules report warnings by default and offer no autofix.

Select a rule by code, short name or qualified name such as
`@lwc/lwc-platform/no-wire-service`. The `LP03` prefix selects LP030 and LP031.

### LP002

`no-aura-libs` flags Aura library imports such as `import 'ui:lib';`.
Both parts must contain only ASCII letters, digits or underscores.

### LP003

`no-community-import` flags module names starting with `@salesforce/community`,
including `@salesforce/community/Id`. These imports restrict where a component can run.

### LP030

`no-site-import` flags module names starting with `@salesforce/site`, including
`@salesforce/site/Id`. As with LP003, the prefix does not require a trailing slash.

### LP031

`no-wire-service` flags the exact module name `wire-service`. For the LWC wire
decorator, use `import { wire } from 'lwc';`.

## Regex rules

All six built-in [Salesforce Code Analyzer Regex rules](https://developer.salesforce.com/docs/platform/salesforce-code-analyzer/guide/rules-regex.html) run in Rust. Select them with `--select regex`, `--select AL9`, or their individual names. They check source text, including comments and string literals.

Use [custom Regex rules](configuration.md#custom-regex-rules) for project conventions. The `regex` category includes these additional rules.

| Built-in checks | Files |
| --- | --- |
| AL901, AL902, AL905 | Apex classes and triggers |
| AL903 | All text files |
| AL904 | XML, including Flow metadata |
| AL906 | Apex classes with companion metadata |

With all rules enabled, directory scans include text files such as Markdown and JavaScript. Use `exclude` for generated or vendored files, or `--ignore AL903` to disable the built-in all-text check. The manifest filter still limits findings to the selected classes, triggers and flows.

AL904 flags API versions at or below the Salesforce release from three years ago, using Code Analyzer's seasonal cutoff. It also checks `.flow-meta.xml`. AL906 looks for a private method in a virtual or abstract class and checks the adjacent `-meta.xml` for an API version below 61.0. Missing metadata skips AL906.

[Back to the documentation index](../README.md#documentation)
