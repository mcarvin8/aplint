# Lightning rule audit

LWC JavaScript checks share one parse. Expression checks use Oxc semantic nodes
and scope bindings. Import-only selections skip semantic analysis. Class checks validate `@api` and
`@track`. Wire checks resolve adapter imports by symbol. Aura controllers, helpers and renderers use Oxc script mode and a separate rule category.

The [48 LWC JavaScript rules](rules.md#lwc-javascript) cover every rule in the
[Code Analyzer 5.17.0 inventory](#scope-and-evidence) for the audited Salesforce
namespaces. They run natively with Oxc 0.75.0. Rows with a dash in the CA column
are outside that inventory. [AU001 through AU008](rules.md#au001) are available for Aura scripts. ESLint is only needed for comparison.

## LWC TypeScript audit

The pinned Code Analyzer ESLint engine 0.48.0 exposes different rule sets for
JavaScript and TypeScript. Its default TypeScript configuration has no Salesforce
Lightning rules in the three audited namespaces. Applying aplint's LWC checks to
typed bundles would extend coverage beyond that configuration.

The [scope probe](../scripts/audit-lwc-ts.cjs) creates four clean workspaces. It
counts all rules returned by `describeRules`, then runs only the available Lightning
rules and `@typescript-eslint/no-unused-vars`. Counts describe available rules,
not the recommended preset. The mixed workspace adds a JS helper importing
`wire-service` alongside the typed component.

| Workspace | Available | Lightning | typescript-eslint | Selected findings |
| --- | ---: | ---: | ---: | --- |
| JS component | 401 | 48 | 0 | LP031, LT004, LW019 |
| TS component with project | 428 | 0 | 136 | Unused variable |
| TS project with JS helper | 537 | 48 | 136 | Unused variable in TS, LP031 in JS |
| TS component without project | 428 | 0 | 136 | Parser error logged, no findings |

Use Node 24 from the repository root. The engine installation matches the
[LWC benchmark](../.github/actions/benchmark-lwc/action.yml). The probe checks
parser logs because an empty findings list can hide a failed scan.

```sh
npm install --prefix target/lwc-engine --ignore-scripts --no-save @salesforce/code-analyzer-eslint-engine@0.48.0 @salesforce/code-analyzer-engine-api@0.43.0
node scripts/audit-lwc-ts.cjs
cargo test --locked --lib typescript_
```

### Native parser and scope

Oxc 0.75.0 parses the typed component with decorators, a type-only import and
optional and definite-assignment fields. The Rust tests compare rule codes and
positions across JS and TS parser modes on all 48 existing JS fixtures with
default rule options. They also check LP031, LT004, LW019 and LW031 on a typed
component. LT004 reports a string literal passed to Apex and skips a variable
annotated as a string. This scanner does no TypeScript type inference.

The CLI, workspace API and language server now select direct LWC `.ts` modules
alongside JS using the existing `lwc` selector. Both languages share bundle
manifest filtering. Declaration files, TSX and nested tests are excluded.

### Typed syntax parity

The [typed fixtures](../tests/fixtures/lwc-ts) run all 48 Lightning rules explicitly
with `@typescript-eslint/parser` 8.79.0 and TypeScript 5.9.3. The parser and compiler
are comparison dependencies only. No general typescript-eslint rules are enabled.
Both tools reported the same 29 findings across the three modules.

- **Imports.** Module and named import restrictions can apply to type-only imports,
  mixed specifiers and type exports. LW017 also checks adapter references in
  `typeof` type queries.
- **Calls.** LT004 checks direct literal arguments including generic calls. A type
  assertion or `satisfies` expression around an argument changes the syntax the
  rule sees. LW009 and LP028 also distinguish direct identifiers from wrapped ones.
- **Components.** The fixture covers decorators, class inheritance and definite
  assignment. A wrapped wire adapter can trigger LW031 and LW017 together. The
  comparison counts duplicate reports separately.

The [TypeScript benchmark](benchmarks.md#lwc-typescript) uses the same explicit
plugin configuration on eight upstream modules. All eight findings matched.
Gearset contributed five, the Salesforce DX demo one and the Salesforce LWC
playground two. This small sample complements the targeted fixtures.

## Automated parity checks

The [comparison workflow](../.github/workflows/compare.yml) checks LWC changes in pull
requests. Select `lwc` for a manual run. The job compares the native rule catalog with
the names and qualified selectors in `scripts/compare_lwc.cjs`, then checks each rule's fixture and the pinned
LWC Recipes modules. It fails on missing or extra diagnostics, including duplicates.
The `compare-lwc` artifact contains `summary.md` and `parity.json` with both tools'
findings and the differences.

Run from the repository root with Node.js 24. Omit the final argument to check fixtures
alone. Use `target/debug/aplint.exe` on Windows.

```sh
cargo build --locked
npm ci --prefix scripts/lwc --ignore-scripts
git clone https://github.com/trailheadapps/lwc-recipes.git target/lwc-recipes
git -C target/lwc-recipes checkout --detach d8585027681f2889f154eb4e06b8071262ff682b
node scripts/compare_lwc.cjs target/debug/aplint target/lwc-recipes
```

Local reports go to `compare-out/lwc` unless `OUT` is set. The comparison checks rule
identity, relative file path, line, Unicode column and severity. It maps Code Analyzer
severity 2 to ESLint error and severity 3 to warning. The comparison configures `c/legacy` as deprecated for LP005 in both tools.
All 293 JavaScript fixture findings matched across 48 rules. Both tools also reported the same
seven LP009 findings across 133 original modules. Four timer calls in the corpus
have named ESLint line directives that suppress LW005 while still triggering LP009. The plugin uses column zero for
LP009, which the comparison maps to the first column of the line.

The [performance comparison](benchmarks.md#lwc-performance) runs the Code Analyzer
engine with its own preset and the same fixture-only LP005 configuration. That
preset enables `disallowUnderscoreUppercaseMix` for LW028. The 48-rule comparison
matched 293 fixture findings and recorded one additional LW028 finding from Code
Analyzer. With default project settings, both tools reported seven LP009 findings
in the 133 LWC Recipes modules and one in the 17 Dreamhouse modules.

## Previous corpus probes

The original four rules were also tested on real components. At commit `d858502` of
[LWC Recipes](https://github.com/trailheadapps/lwc-recipes/tree/d8585027681f2889f154eb4e06b8071262ff682b),
the original 133 bundle modules produced no findings. Appending `import 'wire-service';`
to temporary copies produced 133 LP031 findings. With all 25 rules, the same modules
produced no findings. Adding one LW009, LW012, LP001 and LP028 example per copy
produced all 532 expected findings.

With decorator checks enabled, both tools reported zero findings on the original 133
modules. Adding a temporary class with one violation of each decorator rule to every
module produced 399 matching findings. Babel parses legacy decorator syntax for the
ESLint comparison only. Native checks reuse the existing Oxc class nodes.

The wire comparison uses both adapter lists from the Salesforce ESLint LWC base
configuration 4.1.2. Fixtures exercise every restricted Lightning export and the
Commerce and Experience patterns. Both tools reported zero findings on the original
133 modules. Adding one violation of each wire rule per copy produced 532 matching
findings. A class-level `@wire(adapter)` crashes the pinned ESLint unknown-adapter
rule during scope lookup. A separate native test verifies LW031 on this invalid target.

LT004 matched 16 fixture findings against the Salesforce Lightning plugin. Both tools
reported zero findings on the 133 original modules. In temporary copies, each module
called an Apex method with a numeric constant and a continuation with two arguments.
Both tools reported the same 266 violations and accepted the accompanying object
and zero-argument calls.

## Scope and evidence

The four plugin exports contain **76 rules**. Salesforce Code Analyzer 5.17.0 listed **48**
under these exact namespaces, all tagged Recommended. This excludes generic ESLint,
TypeScript, accessibility, Jest and design system checks, plus HTML, CSS and Aura markup.
The [ESLint engine](https://developer.salesforce.com/docs/platform/salesforce-code-analyzer/guide/engine-eslint.html)
catalog and standalone presets answer different questions.

| Package snapshot | Exported | CA | License |
| --- | ---: | ---: | --- |
| [@lwc/eslint-plugin-lwc 3.5.0](https://www.npmjs.com/package/@lwc/eslint-plugin-lwc/v/3.5.0) | 31 | 17 | MIT |
| [@lwc/eslint-plugin-lwc-platform 6.3.0](https://www.npmjs.com/package/@lwc/eslint-plugin-lwc-platform/v/6.3.0) | 33 | 30 | MIT |
| [@salesforce/eslint-plugin-aura 3.0.0](https://www.npmjs.com/package/@salesforce/eslint-plugin-aura/v/3.0.0) | 8 | 0 | BSD-3-Clause |
| [@salesforce/eslint-plugin-lightning 2.0.0](https://www.npmjs.com/package/@salesforce/eslint-plugin-lightning/v/2.0.0) | 4 | 1 | MIT |

Use independent Rust checks and original fixtures. Retain required notices if importing
licensed code or tables. Keep upstream tools in comparison CI only.

### Reproduce the scope probe

Use a clean workspace without ESLint overrides. Put this same function in four files under
`force-app/main/default/` at `lwc/probe/probe.js`, `lwc/sample/sample.ts`,
`aura/Probe/ProbeController.js` and `other/control.js`.

```js
function probe() { document.querySelector("div").innerHTML = process.env.TEST; $A.get("x"); }
```

```sh
sf code-analyzer rules --rule-selector eslint:all --output-file rules.json
sf code-analyzer run -w force-app -r eslint:Recommended -f findings.json
```

Each JS file triggered LW009, LW012, LP001 and LP028, even the Aura and control files.
Without a TS project, the parser rejected the TS file. With
`{"include":["**/*.ts"]}` in `force-app/tsconfig.json`, only
`@typescript-eslint/no-unused-vars` fired there. This probes four patterns only.
Filter by engine when counting findings. Local Java engine initialization errors were
excluded from the ESLint results.

Applying LP001 to Aura would flag normal framework usage. Track path exclusions
separately from rule mismatches. See the [TypeScript audit](#lwc-typescript-audit)
for the later mixed-workspace probe and the Aura rule inventory below
for the explicit plugin selection.

## Inventory

Join exported rule keys to `rules.json` by the full heading prefix and rule name.
CA gives the numeric severity. Propose aplint error for 2 and warning for 3.
A dash means absent in that column. AU001 and AU003 through AU006 run by default on Aura scripts. AU006 is outside the plugin recommended preset. Select `locker` to enable AU002, AU007 and AU008.

Preset summarizes explicit error settings in the JS
[Salesforce LWC config 4.1.2](https://www.npmjs.com/package/@salesforce/eslint-config-lwc/v/4.1.2)
and the platform and Aura plugins. R means recommended, E extended only, S server-side
rendering, K Locker only. Off means explicitly disabled in recommended. Lightning has no
bundled preset. LP033 is recommended upstream but absent from this CA inventory.

Cost estimates assume a working parser. L uses local syntax, M needs bindings, context
or policy tables, H needs multi-node analysis or substantial policy validation.
**All 76 start diagnostic-only.** Only LW001 and LW002 declare upstream code fixes.
Review symbol references and module compatibility before offering either edit.

### `@lwc/lwc/`

| ID | Rule | CA | Preset | Cost | Required evidence |
| --- | --- | --- | --- | --- | --- |
| LW001 | `consistent-component-name` | - | - | M | File stem and exported class references (review edit) |
| LW002 | `newer-version-available` | 3 | R | H | Module upgrade map and removed exports |
| LW003 | `no-api-reassignments` | 3 | R | H | Public field bindings and writes |
| LW004 | `no-async-await` | - | E | L | Async functions and await expressions |
| LW005 | `no-async-operation` | 3 | R | M | Timer calls and global bindings |
| LW006 | `no-attributes-during-construction` | 3 | R | H | Constructor context and attribute mutations |
| LW007 | `no-deprecated` | 3 | R | M | Deprecated attribute observation members |
| LW008 | `no-disallowed-lwc-imports` | 3 | R | M | Imported names and allowed exports |
| LW009 | `no-document-query` | 3 | R | M | Document receiver and query methods |
| LW010 | `no-dupe-class-members` | - | Off | M | Paired accessors and computed keys |
| LW011 | `no-for-of` | - | E | L | For-of statements |
| LW012 | `no-inner-html` | 2 | R | M | HTML sinks and assignment targets |
| LW013 | `no-leading-uppercase-api-name` | 3 | R | M | Literal decorator identifiers and member spelling |
| LW014 | `no-leaky-event-listeners` | - | - | H | Listener identity and lifecycle cleanup |
| LW015 | `no-rest-parameter` | - | E | L | Rest parameters in functions |
| LW016 | `no-template-children` | 3 | R | M | Template receiver and child access |
| LW017 | `no-unexpected-wire-adapter-usages` | 3 | R | H | Adapter binding and allowed call sites |
| LW018 | `no-unknown-wire-adapters` | 3 | R | H | Adapter registry and wire references |
| LW019 | `prefer-custom-event` | 3 | R | M | Event constructor binding |
| LW020 | `ssr-no-disallowed-lwc-imports` | - | - | M | SSR import policy |
| LW021 | `ssr-no-form-factor` | - | S | L | Form factor imports |
| LW022 | `ssr-no-host-mutation-in-connected-callback` | - | S | H | Lifecycle and host writes |
| LW023 | `ssr-no-node-env` | - | S | M | Environment references |
| LW024 | `ssr-no-restricted-browser-globals` | - | S | M | Global references and allowlist |
| LW025 | `ssr-no-static-imports-of-user-specific-scoped-modules` | - | S | L | Static scoped module paths |
| LW026 | `ssr-no-unsupported-node-api` | - | S | M | Node module and API references |
| LW027 | `ssr-no-unsupported-properties` | - | S | M | Unsupported property list |
| LW028 | `valid-api` | 3 | R | H | Decorator arguments and member conflicts |
| LW029 | `valid-graphql-wire-adapter-callback-parameters` | 3 | R | H | GraphQL adapter and callback destructuring |
| LW030 | `valid-track` | 3 | R | M | Decorator targets and calls |
| LW031 | `valid-wire` | 3 | R | H | Adapter expressions and reactive parameters |

### `@lwc/lwc-platform/`

| ID | Rule | CA | Preset | Cost | Required evidence |
| --- | --- | --- | --- | --- | --- |
| LP001 | `no-aura` | 3 | R | M | Global $A references |
| LP002 | `no-aura-libs` | 3 | R | L | Aura library specifiers |
| LP003 | `no-community-import` | 3 | R | L | Community module paths |
| LP004 | `no-create-context-provider` | 3 | R | M | Named context provider imports |
| LP005 | `no-deprecated-module-import` | 3 | R | M | Deprecated specifier map |
| LP006 | `no-dynamic-import` | - | Off | L | Import expressions |
| LP007 | `no-dynamic-import-identifier` | 3 | R | M | Nonliteral import operands |
| LP008 | `no-dynamic-import-relative-path-string` | - | Off | L | Relative dynamic import strings |
| LP009 | `no-inline-disable` | 3 | R | M | ESLint directive comments and options |
| LP010 | `no-interop` | 3 | R | L | Aura module imports |
| LP011 | `no-interop-create` | 3 | R | M | Aura export createComponent |
| LP012 | `no-interop-dispatch` | 3 | R | M | Aura export dispatchGlobalEvent |
| LP013 | `no-interop-execute` | 3 | R | M | Aura export executeGlobalController |
| LP014 | `no-interop-execute-controller-with-client-def` | 3 | R | M | Aura export executeControllerWithClientSideActionDef |
| LP015 | `no-interop-execute-privileged` | 3 | R | M | Aura export unstable_executeGlobalControllerPrivileged |
| LP016 | `no-interop-execute-raw-response` | 3 | R | M | Aura export executeGlobalControllerRawResponse |
| LP017 | `no-interop-execute-with-callback` | 3 | R | M | Aura export executeGlobalControllerWithCallback |
| LP018 | `no-interop-get-event` | 3 | R | M | Aura export getEventDef |
| LP019 | `no-interop-get-module` | 3 | R | M | Aura export getModule |
| LP020 | `no-interop-is-external-definition` | 3 | R | M | Aura export isExternalDefinition |
| LP021 | `no-interop-load-definitions` | 3 | R | M | Aura export unstable_loadComponentDefs |
| LP022 | `no-interop-module-instrumentation` | 3 | R | L | Module aura-instrumentation |
| LP023 | `no-interop-module-storage` | 3 | R | L | Module aura-storage |
| LP024 | `no-interop-register` | 3 | R | M | Aura export registerModule |
| LP025 | `no-interop-render` | 3 | R | M | Aura export renderComponent |
| LP026 | `no-interop-sanitize` | 3 | R | M | Aura export sanitizeDOM |
| LP027 | `no-lds-aura-controller-method` | 3 | R | M | LDS controller import and exported name |
| LP028 | `no-process-env` | 3 | R | M | Global process references |
| LP029 | `no-restricted-namespaces` | 3 | R | M | Namespace list on imports and re-exports |
| LP030 | `no-site-import` | 3 | R | L | Site module paths |
| LP031 | `no-wire-service` | 3 | R | L | Wire service module paths |
| LP032 | `valid-dynamic-import-hint` | 3 | R | M | Import expression and attached comments |
| LP033 | `valid-offline-wire` | - | R | H | Offline adapter policy and wire config |

### `@salesforce/aura/`

With AU001 and AU003 through AU006 enabled explicitly in script mode, aplint and
`@salesforce/eslint-plugin-aura` 3.0.0 reported the same 42 findings across the
five rule fixtures by rule, line, Unicode column and severity.

With all eight rules enabled, both tools reported the same 55 findings across the
eight fixtures. Separate probes matched on 387 findings across 918 intrinsic
expressions, 144 across 520 document expressions and 82 across 82 blocked window
accesses and calls.

AU001 checks 34 top-level members and 293 members across 11 services. A separate
probe compared the member itself, `.apply()`, `.call()`, an invalid child and an
unknown name for every entry. Both tools reported the same 654 findings across
1,635 expressions. See the [API data notice](../THIRD-PARTY-NOTICES.txt).
AU001 resolves local bindings and flags quoted member access. AU003 through AU006 match
`$A` by identifier spelling, including computed identifiers such as `$A[error]()`.
Quoted property names such as `$A['error']()` are skipped.

| ID | Rule | CA | Preset | Cost | Required evidence |
| --- | --- | --- | --- | --- | --- |
| AU001 | `aura-api` | - | R | H | Versioned Aura API member tree |
| AU002 | `ecma-intrinsics` | - | K | H | Intrinsic allowlist and shadowing |
| AU003 | `getevt-markup-prefix` | - | R | M | Event lookup and literal prefix |
| AU004 | `no-deprecated-aura-error` | - | R | M | Direct $A error calls |
| AU005 | `no-deprecated-component-creation` | - | R | M | Deprecated creation call paths |
| AU006 | `no-deprecated-event-creation` | - | - | M | Deprecated event factories |
| AU007 | `secure-document` | - | K | H | Locker document allowlist |
| AU008 | `secure-window` | - | K | H | Locker window blocklist |

### `@salesforce/lightning/`

| ID | Rule | CA | Preset | Cost | Required evidence |
| --- | --- | --- | --- | --- | --- |
| LT001 | `no-aura-localization-service` | - | - | M | Aura localization member paths |
| LT002 | `no-moment` | - | - | M | Moment imports and references |
| LT003 | `prefer-i18n-service` | - | - | M | Intl constructor bindings |
| LT004 | `valid-apex-method-invocation` | 3 | - | M | Apex and continuation imports, arity and argument shape |

## Implementation sequence

1. **Parser spike.** Try [Oxc 0.75.0](https://docs.rs/crate/oxc_parser/0.75.0)
   first. Its declared Rust floor matches aplint's 1.85. Verify the entire dependency
   graph on 1.85. Parse a decorated JS class, a typed wire field, an Aura object
   expression, malformed editor buffers and non-ASCII spans. Check alias resolution
   with [Oxc semantics](https://docs.rs/oxc_semantic/0.75.0/oxc_semantic/).
   Compare cold build time, stripped binary size and warm lint time before committing.
   [SWC](https://docs.rs/swc_ecma_parser/latest/swc_ecma_parser/struct.EsSyntax.html)
   offers explicit decorator options if Oxc rejects Salesforce syntax.
   [Tree-sitter](https://github.com/tree-sitter/tree-sitter-typescript) fits the Apex
   traversal model and error recovery but requires separate JS/TS grammars and binding
   work. These are candidates pending measurement.
2. **First PR.** Parse each module once. Dispatch import facts to LP002, LP003, LP030
   and LP031. Test side-effect imports, aliases, similar module names, comments, strings
   and dynamic imports separately. Verify exact matches with pinned ESLint fixtures.
   Preserve the original module name, imported symbol, local binding and byte span.
   LP010 through LP026 use this visitor. The pinned plugin reports only LP011 on
   `import { createComponent as make } from "aura"`, at the imported identifier.
3. **Integration gate.** Route JS through `Linter::lint` before Apex parsing. Preserve
   regex checks, suppressions, severity overrides, baselines and SARIF. Test full upstream
   aliases and prefixes against custom regex names, which may already use these IDs.
   Resolve collisions before freezing IDs. Scope `LightningComponentBundle` by bundle in
   manifests. Verify CLI, Node, cache invalidation and LSP UTF-16 ranges on unsaved edits.
   Check that Apex-only scans incur no JS parsing.
4. **Bindings and decorators.** LW009, LW012, LP001 and LP028 now cover the
   probe above plus shadowed locals. LT004 resolves default Apex and continuation
   imports and checks argument count and shape without looking up Apex signatures. Capture effective ESLint
   options for version maps, namespace restrictions and wire adapters before porting.
5. **Parity and rollout.** Compare cold and repeated runs on a pinned
   [LWC Recipes](https://github.com/trailheadapps/lwc-recipes) revision. Record file sets,
   parser failures, per-rule counts and differences by path and span. Publish only
   measured coverage. Aura discovery uses `AuraDefinitionBundle`. Check AU001 and AU003 through AU006
   against the plugin explicitly and keep Locker checks opt-in.

[Back to roadmap](roadmap.md)
