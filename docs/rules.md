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

## Apex graph preview

```sh
aplint check . --select graph
aplint check . --select GE002,GE003 --manifest package.xml
```

These experimental checks run in Rust. Default scans skip them. Select `graph`, a rule
name or code, or explicitly select `ALL`. PMD ruleset export excludes these checks.
For the Rust API, call `Linter::set_apex` with all sources before linting, or use `Workspace`.
A manifest limits reports while the index includes other declared package directories.
Outside a Salesforce project, provide all relevant files together.

### GE001

**UnimplementedType** (info) reports a non-global interface or abstract class
when the index contains no implementation or extension. A subclass counts even when
abstract. Nested types use the enclosing class name. For example, implementing
`Sender.Handler` leaves `Receiver.Handler` independent. Duplicate qualified names are skipped. Missing declared package directories cause
an error with GE001 enabled. Exclusions and external packages can hide implementations.

### GE002

**AvoidDatabaseOperationInLoop** (error) reports DML, inline queries and common
`Database` query and write methods reached inside loops, including through helpers.
The iterable in `for (Account a : [SELECT Id FROM Account])` runs once. For example,
if a loop calls `Helper.save(a)` which performs an update, the finding points at
`Helper.save(a)` and includes a trace such as `service.run:4 -> helper.save:8 -> DML`.
Collect records and update the collection once after the loop.

### GE003

**AvoidMultipleMassSchemaLookups** (error) reports a repeated `Schema.getGlobalDescribe`
or `Schema.describeSObjects` on a possible path, including a lookup inside a loop.
Cache the first result. Separate arms of an `if/else` each doing one lookup are safe.
A returning or throwing branch does not carry its lookup into the next statement.

### Resolution limits

GE002 and GE003 start at each indexed non-test method in a top-level class. They
follow unqualified, `this` and class-name calls, plus simple receivers declared as
parameters or local variables. Matching uses case-insensitive owner, name and argument count. Same-arity overloads and duplicate owners are skipped. A recursive
call cycle terminates because each method keeps one shortest witness per operation kind.
The trace uses method names and one-based lines. A helper's own repeated lookups
are reported there. Callers see one representative lookup per invocation.

This preview does not model runtime dispatch, inferred types, constructors, trigger
bodies, external code or Salesforce entry points. Fields and chained calls can remain unresolved. Loop bodies may repeat. Conditions are not evaluated,
and complex control flow such as switch and exception handling can produce inaccurate
paths. A clean scan cannot establish full coverage. Direct findings may overlap AL501
and AL505. See the [Salesforce Graph Engine control results](graph-validation.md).

## Salesforce metadata

Permission set, profile, Flow and LWC reference checks require an explicit inventory declaration for each type.
Enable only the types whose local definitions are complete in your checkout. These settings
apply to every project in the scan, even when a manifest limits the reported files.

```toml
[metadata]
complete-apex-classes = true  # MD001, MD004, MD006, MD007 and MD008
complete-custom-objects = true  # MD002 and MD009
complete-custom-fields = true  # MD003 and MD010
complete-flows = true  # MD005
```

Run `aplint check force-app --select metadata` to check only metadata references. The default
selection includes each enabled rule. If your config lists selectors, add `metadata` or
the individual rule names or codes. Selecting `ALL` alone cannot assert completeness.

All ten rules run in CLI and Rust workspace scans. The nearest `sfdx-project.json`
defines the lookup scope. The [manifest](ci.md#linting-only-what-a-pull-request-changes)
can select a single `PermissionSet`, `Profile`, `Flow` or `LightningComponentBundle` while definitions in other package
directories remain visible. Missing packages or excluded definitions weaken the corresponding
inventory. Ambiguous names, external or unknown namespaces and malformed XML stay silent.
Use per-file ignores, severity overrides or a baseline to manage exceptions.

### MD001

**MissingApexClass** warns when a permission set or profile names a local Apex class
that is absent from the project's package directories. It reads direct `classAccesses/apexClass`
values in `.permissionset-meta.xml` and `.profile-meta.xml` files, including entries with
`enabled` set to false.

### MD002

**MissingCustomObject** warns when `objectPermissions/object` names a local `__c` object
without a matching `.object-meta.xml` or `.object` definition. Standard objects such as
`Account` do not require a local definition. Set `complete-custom-objects = true` in
`[metadata]` to enable this rule.

### MD003

**MissingCustomField** warns when `fieldPermissions/field` references a missing local
`__c` field. Set `complete-custom-fields = true` in `[metadata]` only for projects with
decomposed field definitions. This works independently of MD002.

For example, `Account.Region__c` needs `objects/Account/fields/Region__c.field-meta.xml`
even if there is no local `Account.object-meta.xml`. For `Property__c.Region__c`, the
check first requires a unique `Property__c.object-meta.xml`. This avoids additional field
warnings when the parent object is missing. MD002 checks explicit object permissions only.
Standard fields such as `Property__c.Name`, relationship paths, generated components
and fields on unsupported object types are skipped.

### MD004

**MissingFlowApexAction** warns when a Flow's `actionCalls/actionName` refers to a
missing Apex class. It checks only literal actions with `actionType` set to `apex`.
Built-in actions, dynamic values and managed-package actions are skipped. Finding the
class does not verify its invocable method, parameters or permissions.

With `complete-apex-classes = true`, the default selection checks Flow actions,
permission entries and LWC Apex imports. Select `MD001` for just the permission
check for Apex classes.

### MD005

**MissingSubflow** warns when a literal `subflows/flowName` has no local target.
Enable `complete-flows = true` only if all local Flows are present. Lookup covers
`.flow-meta.xml` and `.flow` across the project's package directories. Numbered
versions such as `Review-3.flow` count as evidence that `Review` exists. The check
does not determine whether a version is active.

Run `aplint check force-app --select MD004,MD005` to check only Flow references.
These metadata checks read direct references in well-formed Flow XML, including
drafts and unreachable elements. The separate `flow` selector retains its existing
Flow Scanner behavior, including cycle detection with `AL701`.

### LWC Apex imports

Enable `complete-apex-classes = true` in `[metadata]` only when the checkout contains
all local Apex classes. This setting also enables the following three checks in the
default selection. To run just these checks, use
`aplint check force-app --select MD006,MD007,MD008`.

APLint reads static default imports from `@salesforce/apex/` and
`@salesforce/apexContinuation/` in LWC JavaScript and TypeScript. The imported path
determines the target, so a local alias works.

```js
import load from '@salesforce/apex/ContactController.getContactList';
```

The checks skip type-only and dynamic imports, tests, mocks and declaration files.
An LWC-only manifest still uses Apex definitions from other package directories.
These checks do not verify package visibility, argument types or wire cacheability.

### MD006

**MissingLwcApexClass** warns if the imported class is missing. In the example above,
a missing `ContactController` produces only MD006. Managed and unknown namespaces stay
silent.

### MD007

**MissingLwcApexMethod** warns when the local class exists but does not declare
the imported method. A method inside a nested class does not satisfy the import.
Method checks skip unreadable or malformed Apex, mismatched class names and classes
with a superclass where inherited methods could affect resolution.

### MD008

**UnexposedLwcApexMethod** warns when a uniquely identified method lacks one of the
[Salesforce exposure requirements](https://developer.salesforce.com/docs/platform/lwc/guide/apex-expose-method.html).
The method needs `@AuraEnabled`, `static` and either `public` or `global` visibility.
Overloaded names are skipped because the import does not identify a unique declaration.

### LWC schema imports

APLint checks static default imports from `@salesforce/schema/` in LWC JavaScript and
TypeScript. The same inventory settings used for permissions enable the corresponding
LWC checks. Run `aplint check force-app --select MD009,MD010` to check only schema
imports, or `--ignore MD009,MD010` to keep the permission checks without these rules.

```js
import PROPERTY from '@salesforce/schema/Property__c';
import PRICE from '@salesforce/schema/Property__c.Price__c';
import REGION from '@salesforce/schema/Account.Region__c';
```

### MD009

**MissingLwcCustomObject** warns when a local `__c` object in an schema
import is missing. Enable `complete-custom-objects = true` in `[metadata]` only when all
local custom objects are present. In the example, a missing `Property__c` produces an
object warning at each affected import. APLint skips the field warning for that parent.

### MD010

**MissingLwcCustomField** warns when an import references a missing local `__c`
field. Enable `complete-custom-fields = true` for a complete set of decomposed fields.
This setting works independently of MD009. APLint checks `Account.Region__c` without
requiring a local Account file. For `Property__c.Price__c`, it requires a unique local
`Property__c.object-meta.xml` before reporting a missing field.

APLint follows up to three parent relationships in a static import such as
`Property__c.Broker__r.Email__c`. It reads `Broker__c.field-meta.xml` and checks
`Email__c` on the single `referenceTo` object. A missing custom lookup produces
MD010. A missing target object produces MD009. For standard relationships such as
`Parent`, traversal requires local `ParentId` field metadata. Ambiguous targets,
dynamic imports and type-only imports are skipped. Standard fields, generated field components and external
package definitions do not need matching local field files.

## Aura JavaScript

Run `aplint check force-app --select aura` to scan controllers, helpers and renderers
directly inside an Aura bundle. For example, `aura/Card/` includes `CardController.js`,
`CardHelper.js` and `CardRenderer.js`. Other JavaScript files, nested tests and
Aura markup are outside this check. Aura scripts use a separate parser mode from
LWC modules, so normal `$A` references do not trigger the LWC rule LP001.

Use `AuraDefinitionBundle` members in `package.xml` to select bundles by directory
name. A wildcard selects all Aura bundles. To check both Lightning formats, set
`select = ["aura", "lwc"]` in `aplint.toml`.

### AU001

`aura-api` checks member access on the global `$A` object, including `window.$A`
and top-level `this.$A`. It skips locally bound variables and reports the first
unsupported member once per chain. For example, `$A.util.addClass()` is valid
and `$A.util.addClas()` triggers a warning. Use dot notation instead of quoted
property names. Supported methods also allow `.call()` and `.apply()`.

The [API list](../src/rules/aura/registry.rs) follows
`@salesforce/eslint-plugin-aura` 3.0.0. A deprecated call can trigger a second,
more specific rule. For example, `$A.error()` triggers AU001 and AU004.
Select AU001 by code, short name or `@salesforce/aura/aura-api`.

### AU003

`getevt-markup-prefix` warns when the first argument to `$A.getEvt()` is a string
literal without the `markup://` prefix. For example, replace `$A.getEvt('c:Ready')`
with `$A.getEvt('markup://c:Ready')`. Dynamic event names are skipped. Select this
rule with `AU003` or `@salesforce/aura/getevt-markup-prefix`.

### AU004

`no-deprecated-aura-error` flags calls to `$A.error(message)`. Use
`throw new Error(message)` to signal a failure.

### AU005

`no-deprecated-component-creation` flags calls to `$A.newCmp`, `$A.newCmpAsync`,
`$A.newCmpDeprecated`, `$A.newComponentDeprecated`, `$A.componentService.newComponent`
and `$A.componentService.newComponentDeprecated`. Review the callback and arguments
when migrating to `$A.createComponent`.

### AU006

`no-deprecated-event-creation` flags `$A.get()` when its first argument is a string
literal starting with `e.` and containing a colon. For example, use
`$A.getEvt('markup://c:Ready')` in place of `$A.get('e.c:Ready')`. Dynamic keys and
ordinary value lookups are skipped. aplint enables AU006 by default. Use
`--ignore AU006` to omit it as the Aura plugin's recommended preset does.

## Lightning Locker

For Aura bundles running under Lightning Locker, use `aplint check force-app --select aura,locker`
to run all eight Aura checks. Default scans and `--select aura` skip the three Locker rules.
Explicit `--select ALL` and `--select AU` include them. Use `--ignore locker` to exclude them.

These checks use the API tables from `@salesforce/eslint-plugin-aura` 3.0.0. They check
global references and skip locally defined names.

### AU002

`ecma-intrinsics` checks built-in JavaScript members against Locker's supported APIs.
For example, `Array.prototype.map.call(items, fn)` is allowed. Use dot notation
such as `Object.keys` in place of `Object['keys']`.

### AU007

`secure-document` checks global document members. For example, `document.querySelector`
is allowed and `document.invalid` is flagged.

### AU008

`secure-window` flags blocked window members such as `window.top` and
`window['opener']`, as well as direct calls such as `setImmediate(fn)`.

<a id="lwc-javascript"></a>

## LWC JavaScript and TypeScript

Run `aplint check force-app --select lwc` to check imports, expressions and decorators in
JavaScript and TypeScript files directly inside `lwc/<bundle>/`, including helper
modules. Use `LightningComponentBundle` members in a manifest to select both languages
by bundle directory name. LWC checks skip declaration files (`.d.ts`), TSX, nested
Jest tests and Aura scripts. Parsing malformed modules is best effort.

For example, `aplint check force-app/main/default/lwc/card/card.ts --select lwc`
uses the same rules as a JavaScript module. No `tsconfig.json` is required.
The scanner parses TypeScript syntax without inferring types or running
`typescript-eslint`. See the [TypeScript audit](lwc-audit.md#lwc-typescript-audit)
for differences from Code Analyzer. Module restrictions can still apply to
`import type` declarations. For example, LP031 flags imports from `wire-service`
even when they only import a type.

LW012 defaults to error. The other 47 rules default to warning.
None of these rules offer autofixes.

Select a rule by code, short name or qualified name such as
`@lwc/lwc-platform/no-wire-service`. The `LP03` prefix selects LP030 through LP032.

### LT004

`valid-apex-method-invocation` checks direct calls to default imports from
`@salesforce/apex/` and `@salesforce/apexContinuation/`. Pass no arguments or a
single object whose keys are the Apex parameter names.

```js
import search from '@salesforce/apex/AccountController.search';

search('Acme');              // LT004
search('Acme', 10);          // LT004
search({ term: 'Acme', limitSize: 10 });
```

The rule flags multiple arguments and single literals, templates or arrays. It
also checks a `const` initialized directly with one of those values. It skips
mutable bindings and unresolved values. It does not read Apex signatures or
validate parameter names. Select it with `LT004` or
`@salesforce/lightning/valid-apex-method-invocation`.

### LW002

`newer-version-available` recommends `lightning/graphql` for static imports of
`lightning/uiGraphQLApi` unless your component needs Mobile Offline. It reports
a separate finding for each named import of `refreshGraphQL`, including aliases.
Use the wire adapter result's `refresh` method when migrating. Review compatibility
before changing imports. This rule does not rewrite source files.

Add project-specific recommendations in `aplint.toml`. Each entry requires
`replacement` and `message`. The optional `removedExports` list names exports
missing from the replacement. A project entry for an existing module replaces
its entire built-in recommendation.

```toml
[rules.newer-version-available.modulesWithNewerVersions."c/legacy"]
replacement = "c/current"
message = "Migrate to c/current."
removedExports = ["oldHelper"]
```

### LW003

`no-api-reassignments` flags assignments such as `this.value = next` when the
class declares `value` as an `@api` field, getter or setter. Arrow functions
inherit the surrounding receiver. Nested functions and classes have their own
receiver. The check skips public methods, updates such as `this.value++` and
writes to nested properties such as `this.value.name`.

### LW005

`no-async-operation` flags calls to the global `setTimeout`, `setInterval` and
`requestAnimationFrame` functions, including calls through `window`. Local bindings
with the same names are skipped.

### LW006

`no-attributes-during-construction` checks direct assignment statements in the
constructor of a class extending `LightningElement`, including an imported alias.
Assigning `this.title`, `this.role` or another property that reflects to an HTML
attribute can render an attribute during construction. Move the assignment to
`connectedCallback` or declare a field or accessor if the value is local state.
The check skips computed names and assignments nested in conditionals or callbacks.

### LW007

`no-deprecated` reports static `observedAttributes` fields or getters and instance
`attributeChangedCallback` methods on class declarations extending the imported
`LightningElement`, including aliases. Each finding points to the class declaration.
Use a getter and setter to observe changes to a global HTML attribute.

### LW008

`no-disallowed-lwc-imports` checks the public API list from the pinned LWC plugin.
Use named imports such as `import { api as publicApi } from 'lwc'`. Bare, default
and namespace imports, unsupported names, empty re-exports and wildcard re-exports
from `lwc` are flagged. The ESLint allowlist and bare import overrides are not supported.

### LW009

`no-document-query` flags DOM queries such as `document.querySelector('button')` and
`window.document.getElementById('panel')`. The ESLint rule checks the receiver name,
including locally bound `document`. Use a component-scoped query when appropriate.

### LW012

`no-inner-html` flags reads and writes involving `innerHTML`, `outerHTML` or
`insertAdjacentHTML`, including bracket access such as `el['innerHTML']`.
Select it with `@lwc/lwc/no-inner-html` or use `LW` for all core LWC rules.

### LW013

`no-leading-uppercase-api-name` checks that public names start with a lowercase letter.
For example, rename `@api Title` to `@api title`. Like ESLint, this rule reports at the
opening brace of the class and includes the member name in the message.

### LW016

`no-template-children` flags access to `children`, `childNodes`, `firstChild`,
`firstElementChild`, `lastChild` and `lastElementChild` on `this.template`. It also
reports the first restricted property in a destructuring declaration such as
`const { template: { firstChild } } = this`.

### LW017

`no-unexpected-wire-adapter-usages` flags restricted adapters used outside the first
argument of `@wire`. For example, after `import { getRecord as load } from 'lightning/uiRecordApi'`,
`@wire(load, { recordId: '$recordId' }) record;` is valid and `load()` is flagged.
The restriction follows the import binding, so a local parameter named `load` is unaffected.
Apex imports can still be called imperatively.

### LW018

`no-unknown-wire-adapters` checks the import behind an adapter identifier. Salesforce's
preset accepts named and default imports from `lightning/**` and `@salesforce/**`,
plus `*Adapter` exports from `commerce/*Api` and `get*` exports from `experience/*Api`.
Local functions, unresolved names and namespace imports fail this check. LW017 and LW018
use the adapter lists from `@salesforce/eslint-config-lwc` 4.1.2.

### LW019

`prefer-custom-event` flags construction of the global `Event` with `new Event(...)`.
Use `new CustomEvent(...)` to dispatch component events. Locally defined constructors
and qualified names such as `window.Event` are skipped.

### LW028

`valid-api` flags calls such as `@api()`, static public members, duplicate public names,
reserved or ambiguous names and boolean fields initialized to `true`. Decorate only
one accessor in a getter/setter pair. The optional ESLint restriction on mixing
underscores and uppercase letters is disabled.

### LW029

`valid-graphql-wire-adapter-callback-parameters` flags a binding named `error` in
the first destructured object parameter of a method decorated with a `graphql`
argument. Use `result({ data, errors }) {}` for the callback.

### LW030

`valid-track` allows `@track` on instance fields. It flags calls such as `@track()`
and use on classes, methods, accessors or static fields.

LW013, LW028 and LW030 follow the plugin's identifier matching. They recognize `@api`
and `@track` by spelling and skip aliases such as `@publicProp` and `@lwc.api`.

### LW031

`valid-wire` requires an adapter identifier and, when present, an object literal as
the second argument. Apply `@wire` to an instance field or method. Static members,
getters, setters and classes are invalid targets. The check does not validate individual
configuration keys against the adapter's schema.

### LP001

`no-aura` flags the `$A` identifier, including local declarations and property names
such as `window.$A`. A string containing `$A` does not trigger the rule.

### LP002

`no-aura-libs` flags Aura library imports such as `import 'ui:lib';`.
Both parts must contain only ASCII letters, digits or underscores.

### LP003

`no-community-import` flags module names starting with `@salesforce/community`,
including `@salesforce/community/Id`. These imports restrict where a component can run.

### Aura interop imports

Whole-module checks flag side-effect imports, empty import lists, default imports and
namespace imports. Named imports are checked by the original identifier, so
`import { createComponent as make } from 'aura';` reports LP011 only.
A mixed import can report separate findings for each restricted binding.

### LP004

`no-create-context-provider` flags named imports of `createContextProvider` from
`lwc`, including aliases. This platform restriction also applies to the public API.

### LP005

`no-deprecated-module-import` checks static imports and re-exports against exact
module names. The default list is empty. Set your project policy in `aplint.toml`.

```toml
[rules.no-deprecated-module-import]
deprecated = ["c/legacy", "c/oldUtils"]
```

### LP007

`no-dynamic-import-identifier` flags computed module paths such as `import(name)`,
string concatenation and interpolated templates. A literal or a template without
substitutions passes this check.

### LP009

`no-inline-disable` reports each named rule in an `eslint-disable-line` or
`eslint-disable-next-line` line comment. Block comments and directives without rule
names are skipped. Findings point to the beginning of the directive line.

A line comment naming a qualified ESLint rule, such as
`// eslint-disable-next-line @lwc/lwc/no-async-operation`, suppresses that LWC
finding on the target line even when LP009 is disabled. LP009 still reports the
directive when enabled. Use comma-separated names to target multiple rules.
Blanket ESLint directives and block comments do not suppress aplint findings.

To allow specific exceptions, use aplint path globs for each ESLint rule in
`aplint.toml`. Use `**/` to match any leading directories.

```toml
[rules.no-inline-disable.whitelist]
no-console = ["**/lwc/debugPanel/*.js"]
```

### LP010

`no-interop` flags whole-module and default imports from `aura`.

### LP011

`no-interop-create` flags the named `createComponent` export from `aura`.

### LP012

`no-interop-dispatch` flags the named `dispatchGlobalEvent` export from `aura`.

### LP013

`no-interop-execute` flags the named `executeGlobalController` export from `aura`.

### LP014

`no-interop-execute-controller-with-client-def` flags the named `executeControllerWithClientSideActionDef` export from `aura`.

### LP015

`no-interop-execute-privileged` flags the named `unstable_executeGlobalControllerPrivileged` export from `aura`.

### LP016

`no-interop-execute-raw-response` flags the named `executeGlobalControllerRawResponse` export from `aura`.

### LP017

`no-interop-execute-with-callback` flags the named `executeGlobalControllerWithCallback` export from `aura`.

### LP018

`no-interop-get-event` flags the named `getEventDef` export from `aura`.

### LP019

`no-interop-get-module` flags the named `getModule` export from `aura`.

### LP020

`no-interop-is-external-definition` flags the named `isExternalDefinition` export from `aura`.

### LP021

`no-interop-load-definitions` flags the named `unstable_loadComponentDefs` export from `aura`.

### LP022

`no-interop-module-instrumentation` flags whole-module and default imports from `aura-instrumentation`.

### LP023

`no-interop-module-storage` flags whole-module and default imports from `aura-storage`.

### LP024

`no-interop-register` flags the named `registerModule` export from `aura`.

### LP025

`no-interop-render` flags the named `renderComponent` export from `aura`.

### LP026

`no-interop-sanitize` flags the named `sanitizeDOM` export from `aura`.

### LP027

`no-lds-aura-controller-method` flags named imports of
`UnstableAuraControllerMethod` from `force/ldsAuraControllerMethod`, including aliases.

### LP028

`no-process-env` flags standalone `process;` statements and member access such as
`process.env.MODE` and `global.process`. The platform plugin exempts a binding named
`process` in the current scope. A function parameter suppresses the check in that
function body, but a nested block checks its own bindings.

### LP029

`no-restricted-namespaces` checks the namespace before the first slash in static
imports, re-exports and dynamic imports with a string or a template without
substitutions. It skips relative paths. The default is `["forcegen"]`.
A nonempty project list replaces the default.

```toml
[rules.no-restricted-namespaces]
namespaces = ["forcegen", "internal"]
```

### LP030

`no-site-import` flags module names starting with `@salesforce/site`, including
`@salesforce/site/Id`. As with LP003, the prefix does not require a trailing slash.

### LP031

`no-wire-service` flags the exact module name `wire-service`. For the LWC wire
decorator, use `import { wire } from 'lwc';`.

### LP032

`valid-dynamic-import-hint` checks the first comment immediately after a dynamic
import's module argument. The hint requires a literal argument and accepts the
`@salesforce/client/formFactor` key with `SMALL` or `LARGE`. Move ordinary comments
outside the import expression.

```js
import('c/phone' /* "@salesforce/client/formFactor": "SMALL" */);
```

## Regex rules

All six built-in [Salesforce Code Analyzer Regex rules](https://developer.salesforce.com/docs/platform/salesforce-code-analyzer/guide/rules-regex.html) run in Rust. Select them with `--select regex`, `--select AL9`, or their individual names. They check source text, including comments and string literals.

Use [custom Regex rules](configuration.md#custom-regex-rules) for project conventions. The `regex` category includes these additional rules.

| Built-in checks | Files |
| --- | --- |
| AL901, AL902, AL905 | Apex classes and triggers |
| AL903 | All text files |
| AL904 | XML, including Flow metadata |
| AL906 | Apex classes with companion metadata |

With all rules enabled, directory scans include text files such as Markdown and JavaScript. Use `exclude` for generated or vendored files, or `--ignore AL903` to disable the built-in all-text check. The manifest filter still limits findings to the selected members.

AL904 flags API versions at or below the Salesforce release from three years ago, using Code Analyzer's seasonal cutoff. It also checks `.flow-meta.xml`. AL906 looks for a private method in a virtual or abstract class and checks the adjacent `-meta.xml` for an API version below 61.0. Missing metadata skips AL906.

[Back to the documentation index](../README.md#documentation)
