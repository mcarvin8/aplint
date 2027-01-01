# Compatibility and project resolution

See [rule selection](rules.md) for the supported engines and [benchmarks](benchmarks.md) for the comparison methodology.

## Metadata reference resolution

The [metadata checks](rules.md#salesforce-metadata) run offline in CLI and Rust
`Workspace` scans. They require a discoverable `sfdx-project.json` and usable local
`packageDirectories`. A file without a project index produces no metadata findings.
[LSP project mode](lsp.md#analysis-scope) also supports metadata references.
Single-source linting and the default single-file server do not run these checks.

The nearest project supplies local definitions across package directories. The project
namespace can qualify a local name. A declared external namespace does not supply an
inventory of installed components. Unknown namespaces and ambiguous definitions do not
produce missing-target warnings. Optional [package dependency checks](configuration.md#package-dependencies)
use the most specific owning package. Unnamed packages, duplicate identities, incomplete
projects, org-dependent callers and unresolved dependency chains cannot establish a
visibility violation. The check does not validate target-org deployment.

The index uses source filenames for existence. It checks Apex declarations for LWC method
imports, but does not validate Flow invocable signatures, active Flow versions, effective
user permissions or relationships without a unique local `referenceTo`. Findings support severity overrides,
per-file ignores, baselines and SARIF. There are no automatic edits.

With `--cache`, aplint rebuilds the filename index and checks each caller's previous lookups.
Adding, deleting or moving a target can invalidate a caller, as can editing a class whose
methods it imports. Unrelated callers can reuse their diagnostics.
See the [metadata benchmarks](benchmarks.md#metadata-validation) for measurements.

## Project-wide Apex rules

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

### Reviewing `UnusedMethod` findings

A test-only call does not count as production use. aplint follows inheritance, interface implementations and chained calls. When several overloads match the known argument types equally well, aplint treats each as potentially used.

- **Intentional difference from PMD.** Apex Language Server can withhold unused-method findings for a whole class when it encounters a semantic error. aplint keeps checking other methods when it cannot resolve a call such as `ExternalLogger.log()`. An unresolved call alone does not trigger the missing-object rule described above.
- **Resolution limits.** Incomplete type information can make aplint miss a caller or credit a call to the wrong overload or override. Check dynamic calls, inherited methods and similarly named nested types before removing code.

The CLI skips member checks on controllers and extensions referenced by Visualforce pages and components in Salesforce packages. Like PMD, aplint can flag an unused constructor parameter on the declaration line. For unused properties, each accessor starting on the declaration line can produce a finding. The property check skips classes without methods because deserialization can populate their fields.

## Other known differences from PMD

- AppExchange rule `AvoidUnauthorizedGetSessionIdInApex` also reports session ID calls nested inside other calls, such as `request.setHeader('Authorization', 'Bearer ' + UserInfo.getSessionId())`. Code Analyzer 5.17.0 skips some nested calls.

- `ApexAssertionsShouldIncludeMessage` also flags `System.Assert.x(...)` calls, which are the same methods as `Assert.x(...)`; PMD only matches the `Assert.x` spelling.
- `OperationWithLimitsInLoop` also flags `EventBus.publish`, which counts against the DML statement limit.
- `UnusedLocalVariable` treats a `:name` bind in any string literal in scope as a use, since dynamic SOQL often reaches `Database.query` through `String.format`, `+=` or a query builder. PMD only counts binds in literals passed directly to `Database.query`, `getQueryLocator` or `countQuery`. It also counts `this.name` as using a local `name`; aplint doesn't.
- `ApexCRUDViolation` does not support PMD's `<operation>AuthMethodPattern` properties for custom authorization methods yet.
- `ApexBadCrypto` resolves a key or IV variable in scope; PMD matches it by name anywhere in the class, so it also flags a parameter that shares a name with a hardcoded field.
- `CognitiveComplexity` reports `highest 0` for a class with no methods of its own, where PMD prints `highest -2147483648`.
- `AvoidLogicInTrigger` flags loops, SOQL/SOSL and DML in a trigger body; delegating to a handler, including inside `if (Trigger.isBefore)`, is allowed.

The comparison workflow reports the rest, rule by rule.

## Flow rules

Flow rules check `.flow-meta.xml` files (and `.flow` files in Metadata API format). Each has the name of the Code Analyzer Flow Scanner rule it mirrors and Code Analyzer's severity (Critical and High are errors, Moderate warnings, Low info). Lightning Flow Scanner's names and ids for the same check select it too.

`DbInLoop`, `UnreachableElement` and `TriggerCallout` follow connectors the way Flow Scanner's crawler does: a database element is "in a loop" when the crawl reaches it inside a loop body, but not on a fault path taken there.

`CyclicSubflow` follows subflow elements into the other flows aplint checks (a subflow resolves to the flow file of that name in the same folder) and reports the subflow element that calls a flow already on the call stack, replaying Flow Scanner's walk from every flow. Calls to namespaced flows (`ns__Name`) aren't followed. On randomly generated subflow graphs it reports the same elements as Flow Scanner, including the calls Flow Scanner skips: the step right after a subflow returns, and repeat calls to a flow with output variables (aplint compares the input assignments where Flow Scanner compares input dataflows).

`PreventPassingUserDataIntoElementWithSharing`, `PreventPassingUserDataIntoElementWithoutSharing` and `SameRecordUpdate` port Flow Scanner's dataflow analysis: they follow values through assignments, formulas, text templates, loops, lookups and element outputs along the crawl. The first two report a database element (get, create, update or delete records) whose filters or values come from a screen input field or an input variable, in a flow running in system mode with or without sharing (record-triggered flows always run without sharing). `SameRecordUpdate` reports an update, in an after-save record-triggered flow, of the triggering record (by `Id` from `$Record`) on the trigger's object. They also follow subflows the way `CyclicSubflow` resolves them: values passed in a subflow's input assignments reach its elements, which are reported in the subflow's file (with the caller's input sources, and the caller's sharing unless the subflow sets its own system mode), and the subflow's output variables come back to the caller.

On the projects in [`scripts/flow-corpus.txt`](../scripts/flow-corpus.txt) and 560 generated subflow flows, these rules report the same elements as Code Analyzer's Flow Scanner (code-analyzer-flow-engine 0.42.0), checked by the Flow Scanner job in [`compare.yml`](../.github/workflows/compare.yml) (see [Performance and parity](benchmarks.md)). Like Flow Scanner, aplint skips a flow with no label or no start element. Differences:

- Findings are reported at the element's start tag, with its real column; Code Analyzer always reports column 1.
- Flow Scanner reports some flows' findings twice (once per run that reaches them as a subflow); aplint reports each once.
- Flow Scanner fails on some Orchestrator flows and reports nothing at all for them; aplint still runs its element checks (descriptions, hardcoded ids, fault paths, ...) on them. Its connector-based rules (`DbInLoop`, `UnreachableElement`, `TriggerCallout`), like Flow Scanner's, report nothing when they can't build the flow's connector graph.
- `UnusedResource` counts `{!merge fields}` in `<stringValue>` and formula `<expression>` elements as uses. Flow Scanner means to (a missing comma in its list of tags drops them), so it reports resources used only there as unused.
- `TriggerWaitEvent` and `TriggerCallout` check the triggered flow itself; Flow Scanner also follows its subflows and reports waits and callouts there.
- Flow Scanner isn't fully deterministic: a few of its results change with the folder a project is in or the rules run. aplint's are the same every run. [`scripts/flow-parity-known.txt`](../scripts/flow-parity-known.txt) lists the cases seen.

Comment suppressions don't apply to flows; use `ignore` or `per-file-ignores` in `aplint.toml`.

[Back to the documentation index](../README.md#documentation)
