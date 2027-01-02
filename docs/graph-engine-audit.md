# Salesforce Graph Engine feasibility audit

**Implementation update**

The [native preview](rules.md#apex-graph-preview) implements GE001 through GE003.
The source audit below predates the prototype. See the [runtime validation](graph-validation.md) for initial comparisons and gaps.

**Recommendation**

Prototype native Apex analysis for three performance rules. Start with
`UnimplementedType` to verify the type index, then follow database and schema operations
through helper calls. Evaluate nullability and security separately. This audit adds no
executable rules, selectors or coverage claims.

## Reference inventory

[Salesforce Code Analyzer 5.17.0](https://www.npmjs.com/package/@salesforce/plugin-code-analyzer/v/5.17.0)
depends on [SFGE 0.26.0](https://www.npmjs.com/package/@salesforce/code-analyzer-sfge-engine/v/0.26.0).
Its [expected rule catalog][catalog] contains seven Apex rules, all tagged `DevPreview`.
The numeric severities below come from that catalog. The implementation estimates are
specific to aplint. See the [Salesforce rule reference][rules] for entry points,
operations and recognized protections.

| SFGE rule | Severity | Existing support | Work needed for a native check |
| --- | --- | --- | --- |
| `UnimplementedType` | 4 | Project type hierarchy | Find non-global interfaces and abstract classes without implementations or extensions. Distinguish missing packages from an empty set of subtypes. |
| `AvoidDatabaseOperationInLoop` | 2 | [AL501](../src/rules/performance/operation_with_limits_in_loop.rs) | Propagate loop context through calls and report a path to a database operation in a helper. |
| `AvoidMultipleMassSchemaLookups` | 2 | [AL505](../src/rules/performance/operation_with_high_cost_in_loop.rs) | Count expensive describes on one feasible path, including repeated calls to the same helper. |
| `MissingNullCheckOnSoqlVariable` | 3 | Parsed Apex and SOQL | Track guards and reassignment of bind variables up to a WHERE clause. |
| `ApexNullPointerException` | 3 | Apex expressions and type resolution | Track nullability through branches, method returns, aliases and safe navigation. |
| `DatabaseOperationsMustUseWithSharing` | 2 | [AL602](../src/rules/security/apex_sharing_violations.rs) | Carry the effective sharing context from each entry point to the database operation. |
| `ApexFlsViolation` | 2 | [AL607](../src/rules/security/apex_crud_violation.rs) and [metadata index](metadata-audit.md) | Associate each operation with the object and fields it accesses. Check which guards protect those exact values on each path. |

The [retired rule list][retired] and Java class names are insufficient to identify active
checks. In particular, `RemoveUnusedMethod` is absent from the pinned catalog.
[AL310](../src/rules/design/unused_method.rs) stays in the PMD comparison.

This is a source audit. The local CLI could not initialize SFGE without Java. No runtime
agreement, speedup or memory figures have been established.

## First experiment

A component controller iterates over accounts and calls `AccountWriter.save(row)`.
The writer calls `update row` in a separate file. AL501 sees no enclosing loop around
the DML statement. The prototype should explain the chain from controller loop through
the call site to the update. A single bulk update after the loop is the negative control.

1. Extend the [Apex project index](../src/project.rs) with stable method identities,
   call-site locations and candidate targets. Keep unresolved dispatch explicit.
   A method name and argument count alone cannot disambiguate overloads.
2. Record each method's local operations and control flow. Share immutable summaries
   between callers. For schema lookups, distinguish zero, one and two or more operations
   per path. Two mutually exclusive branches each doing one lookup must stay separate.
3. Iterate recursive call groups to a bounded fixed point. Preserve a representative
   source path for each reported operation. Report truncated analysis separately so a
   limit or unresolved call cannot silently become evidence of a clean scan.
4. Build the graph only for explicitly selected checks. Keep the existing PMD rules
   and their findings stable. Use the full project for resolution, even when a manifest
   limits reporting. Test edits to callees outside the manifest.

The [Flow dataflow implementation](../src/flow/taint.rs) provides an example of sharing
analysis between rules. Apex requires its own control flow, dispatch and value model.
A native Rust implementation can use the existing parser without loading SFGE or a JVM.

## Validation before expanding scope

Use a Java-enabled comparison runner with the pinned Code Analyzer plugin. Record the
plugin and Java versions, project revisions, selectors, configuration and workspace roots.
Start in a fixture project with an Apex entry point and at least one helper class.

```sh
sf plugins
java -version
sf code-analyzer rules --workspace . --rule-selector sfge --output-file sfge-rules.json
sf code-analyzer run --workspace . --rule-selector sfge --output-file sfge-results.json
```

Verify that the engine loaded and the inventory matches [the pinned catalog][catalog].
Treat missing engines, internal errors and timeouts as incomplete runs. Save raw outputs
alongside normalized comparisons. Never count an empty failed run as agreement.

| Test group | Positive and negative controls |
| --- | --- |
| Type hierarchy | Unimplemented locals, indirect implementations, global APIs, missing dependency source |
| Call graph | Nested helpers, recursion, interface dispatch, same-arity overloads, unrelated methods |
| Paths | Loop calls, early exits, sequential versus exclusive describes, unreachable branches |
| Nullability | Null assignment, guarded return, reassignment after a guard, safe navigation, SOQL binds |
| Sharing | Explicit and inherited contexts, the same callee reached from different entry points |
| CRUD and field security | Correct and wrong object guards, field-specific guards, user mode, inspected versus discarded sanitized results |

Run the controls first, then pin Apex Recipes, fflib-apex-common, NebulaLogger and NPSP.
Compare rule, entry point, terminal operation, source span and intermediate locations.
Keep counts of unresolved calls, incomplete paths, duplicate PMD findings and reviewed
disagreements. Measure wall time and peak memory separately from finding agreement.
Include a default scan with graph checks disabled to detect extra work.

**Decision for the next milestone.** Proceed beyond the performance prototype only when
the controls distinguish indirect calls from unrelated ones, recursive inputs terminate,
and each reported finding has a reproducible path. Review discrepancies on real projects
before proposing defaults. Security checks need their own validation against Salesforce's
documented protections. A clean partial analysis cannot establish access-control coverage.

[catalog]: https://github.com/forcedotcom/code-analyzer-core/blob/c4d2b6221274ecb975f0b2451327772050b06b7b/packages/code-analyzer-sfge-engine/test/test-data/goldfiles/all_rules.goldfile.json
[rules]: https://developer.salesforce.com/docs/platform/salesforce-code-analyzer/guide/rules-sfge.html
[retired]: https://developer.salesforce.com/docs/platform/salesforce-code-analyzer/guide/rules.html

[Roadmap](roadmap.md)
