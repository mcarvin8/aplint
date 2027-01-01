# Salesforce metadata validation audit

The audit informed [ten metadata rules](rules.md#salesforce-metadata) for permission
sets, profiles, Flow calls and LWC imports. They require explicit inventory settings
to avoid reporting missing definitions in partial checkouts. See the
[configuration guide](configuration.md#salesforce-metadata) for setup and
[resolution limits](compatibility.md#metadata-reference-resolution) for current scope.

## What existing tools cover

| Tool | Useful coverage | Boundary for APLint |
| --- | --- | --- |
| [Salesforce CLI deploy validation](https://github.com/salesforcecli/plugin-deploy-retrieve#sf-project-deploy-validate) | Validates a deployment against a target org | Keep this as the final check for installed packages, licenses and org state. |
| [Salesforce source-deploy-retrieve](https://github.com/forcedotcom/source-deploy-retrieve) | Maps source paths to metadata components and converts formats | Use its registry as a reference for fixtures. Handle decomposed source first. |
| Code Analyzer [PMD](https://developer.salesforce.com/docs/platform/salesforce-code-analyzer/guide/engine-pmd.html) and [Flow Scanner](https://developer.salesforce.com/docs/platform/salesforce-code-analyzer/guide/engine-flow.html) | Apex rules, AppExchange checks and Flow security analysis | A missing declaration is a separate question from whether an operation is secure. |
| APLint | Apex project analysis, Flow cycle detection, LWC Apex call checks and XML duplication | Reuse the parsers. A cycle check, a valid argument shape or repeated XML cannot establish whether a referenced component exists. |

The proposed checks run offline. They cannot infer effective user permissions from a profile
or certify that a deployment will succeed. An omitted access entry is never a missing reference.

## Evidence from five projects

Counts are reference occurrences, including repeated names. Each link pins the source subtree.
Access files include both permission sets and profiles. The last two columns count text markers,
so comments, strings and mocks can contribute.

| Source | Access files | Class | Object | Field | Fields without local file | Flow Apex calls | Subflow names | LWC Apex | LWC schema |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| [Apex Recipes](https://github.com/trailheadapps/apex-recipes/tree/a37f4c18d50745de2aa9f67ea57f0f72bc764ae5/force-app) | 9 | 4 | 16 | 125 | 117 | 0 | 0 | 3 | 0 |
| [Nebula Logger](https://github.com/jongpie/NebulaLogger/tree/b792ac8d8b4eb31b14a164a24951c3cb4125a616/nebula-logger) | 8 | 53 | 20 | 400 | 0 | 10 | 0 | 31 | 15 |
| [NPSP](https://github.com/SalesforceFoundation/NPSP/tree/f5072b44781e7f31cb396c6919cfa7d0ead0ec6a/force-app) | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 111 | 453 |
| [LWC Recipes](https://github.com/trailheadapps/lwc-recipes/tree/d8585027681f2889f154eb4e06b8071262ff682b/force-app) | 2 | 5 | 2 | 24 | 0 | 0 | 0 | 28 | 68 |
| [DreamHouse](https://github.com/trailheadapps/dreamhouse-lwc/tree/3352f7cc61d3ad00ad1cd822822d11a07a9188bb/force-app) | 1 | 3 | 2 | 33 | 1 | 1 | 0 | 5 | 16 |

All 65 class references matched local class filenames. This gives a useful regression set,
but no evidence of recall. Delete or rename a target in a fixture to exercise the failure path.
In contrast, treating every absent field file as an error would flag 118 of 582 references,
including `Account.AccountNumber` and `Property__c.Name`. Even a custom object can have
platform-provided fields. No sampled Flow called a subflow, so test that case separately.

### Reproducing the inventory

1. Enumerate tracked blobs under each linked directory at its pinned revision. Keep the whole
   subtree together for this inventory only. NPSP's `unpackaged` directory is outside the sample.
2. In `*.permissionset-meta.xml` and `*.profile-meta.xml`, ignore XML namespace prefixes and count
   direct `classAccesses/apexClass`, `objectPermissions/object` and `fieldPermissions/field` entries
   regardless of grant flags. Compare case-insensitively against `*.cls` stems and
   `<object>/fields/<field>.field-meta.xml` pairs. Apply no namespace stripping.
3. In `*.flow-meta.xml`, count root `actionCalls` with `actionType` equal to `apex` and
   `subflows/flowName` entries. In `.js` and `.ts` paths under `lwc/` outside `__tests__/`,
   count literal `@salesforce/apex/` and `@salesforce/schema/` occurrences.

## Resolution contract

Separate **where to report** from **where to look up definitions**. A scan of one permission
set still needs all relevant package directories. Start discovery from the referring file,
even if there are no Apex inputs. Reuse project discovery in [workspace.rs](../src/workspace.rs)
and partition declarations by project, package, namespace, kind and qualified name. Preserve
original spelling and source ranges for diagnostics. Never merge unrelated projects by basename.

| Result | Example | Action |
| --- | --- | --- |
| Resolved | The class lives in another visible local package | Accept the reference. |
| External | A declared managed namespace has no local source | Skip. A namespace declaration supplies no member inventory. |
| Unknown | Partial checkout, ignored root, parse failure, ambiguous name, unsupported layout or unknown namespace | Suppress absence findings for the affected scope. |
| Missing | An unambiguous local target is absent from a complete inventory of that kind | Report at the referring value with its expected type and name. |

Read `packageDirectories`, the project namespace and `plugins.dependencies[].namespace`.
Keep package aliases and version IDs distinct from namespaces. Match local qualified names
before treating a dependency as external. Never strip arbitrary prefixes from `ns__Thing__c`
or bind a foreign `ns.Controller` to a local `Controller`. Report package visibility separately in the message when the local graph is conclusive.

Completeness must be an explicit project choice per target kind. A project file, a wildcard
in a manifest or a successful parse of the supplied files alone proves nothing about omitted
components. Extend [manifest matching](../src/manifest.rs) for `PermissionSet` and `Profile`
before enabling these diagnostics. A manifest selects referring members, including wildcards.
It must leave unselected targets available for lookup. Respect exclusions and downgrade
confidence if excluded definitions could change the answer.

## Proposed delivery order

| Step | Check | Limits and regression cases |
| --- | --- | --- |
| 1 | Shared index and permission class access | Resolve local classes across package roots. Test both access formats, namespace collisions, case variants, a metadata-only invocation and a manifest containing only the caller. |
| 2 | Permission object and field references | Resolve custom objects and decomposed custom fields, including `Account.Region__c` without a local Account file. Skip standard and generated fields, relationship traversals and unsupported suffixes. Avoid a second field error when the parent is missing. |
| 3 | Flow Apex actions and subflows | Resolve literal Apex action names to classes and subflow names to Flow definitions. Skip built-in actions, dynamic values and external calls. Test cross-folder calls, missing targets and cycles separately from [cycle detection](../src/flow/subflows.rs). Defer invocable signatures and active-version checks. |
| 4 | LWC Apex imports | Use parsed JS and TS imports. Resolve the class, then the method. Check [exposure requirements](https://developer.salesforce.com/docs/platform/lwc/guide/apex-expose-method.html) only for a uniquely resolved declaration. Test aliases, comments, mocks and ambiguous methods. |
| 5 | LWC schema imports | Start with literal object and direct field imports. Defer [relationship paths](https://developer.salesforce.com/docs/platform/lwc/guide/data-wire-service-about.html) until each hop can be resolved. Test a custom field on a standard object. |

Use the existing selection, severity, suppression and reporting paths. Point SARIF and editor
ranges at the reference, including multiline XML values. Offer no automatic edits. Removing a
permission or changing a Flow target requires a developer decision.

## Performance and release checks

See [Metadata validation benchmarks](benchmarks.md#metadata-validation) for CLI timings,
cache behavior, pinned inputs and the separate correctness checks.

- Build the index once per project only when a selected check needs it. Benchmark an unchanged
  default scan against the current release to detect extra directory walks or XML parsing.
- Measure cold indexing, warm no-op scans and a target rename on Nebula Logger and NPSP.
  Record wall time, peak memory, files parsed and affected callers. Keep the pinned inventory
  separate from correctness tests with seeded missing targets.
- Extend the [workspace cache](../src/workspace/cache.rs) with reverse lookups for both
  resolved and unresolved keys. Adding a previously missing class must clear the warning.
  Invalidate the affected project on package, namespace or completeness changes.
- [Project-mode editor diagnostics](lsp.md#analysis-scope) overlay unsaved sources and
  restore the current disk state on close. The LSP benchmark measures initialization
  and edits to an Apex method through the LWC importer. It checks the importer's
  diagnostic codes against fresh workspace scans of both method variants.

## Implementation status

The Rust library exposes [`metadata::Index`](../src/metadata.rs) for explicit project
lookups. Build it once per project and reuse it across referring files. Workspace scans build it for [permission, Flow and LWC reference checks](rules.md#salesforce-metadata) when the project opts in.

```rust
use aplint::{config::Config, metadata::{Index, Kind, Resolution}};
use std::path::Path;

fn inspect(file: &Path, config: &Config) -> anyhow::Result<()> {
    if let Some(index) = Index::discover(file, config, &[])? {
        if let Resolution::Resolved(class) = index.resolve(Kind::ApexClass, "OrderService") {
            println!("{}", class.path.display());
        }
    }
    Ok(())
}
```

The empty slice keeps absent names unknown. Only pass `&[Kind::ApexClass]` if the project
owns a complete set of local class sources. For explicitly complete kinds, discovery performs
a second filename walk to detect filtered declarations. Missing package directories weaken
all completeness assertions. Ambiguous definitions stay unknown.

The index reads filenames, not declaration bodies. It identifies Apex classes, objects,
decomposed fields and source-format Flows. Callers still need to validate the reference
syntax and decide whether the source format is supported. Method signatures, XML contents,
package visibility and editor overlays remain outside this lookup.

The [LWC Apex checks](rules.md#lwc-apex-imports) parse referenced local classes on demand.
They share a per-scan method summary across importers. The [LWC schema checks](rules.md#lwc-schema-imports)
resolve objects, direct fields and up to three parent relationships through local field XML.
The optional [package graph](configuration.md#package-dependencies) checks visibility at each caller.

[Roadmap](roadmap.md)
