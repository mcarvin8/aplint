# Custom PMD Apex XPath audit

The [native XPath subset](configuration.md#custom-apex-xpath-rules) supports
class, method, call, trigger, annotation, SOQL, string, return and local declaration findings,
enclosing declarations, modifiers,
string predicates, boolean conditions and argument or child counts.
It evaluates compiled predicates during the existing Apex traversal. The general XPath
3.1 evaluator below remains experimental and is absent from the shipped binary.

### Release checks

The [XPath parity workflow](../.github/workflows/xpath.yml) runs on relevant pull
requests and by manual dispatch. It compares migrated rules against a pinned
PMD distribution and fails if a rule never fires or any diagnostic differs.
This synthetic check is separate from the public ruleset import counts below.

Cache tests compare fresh and cached diagnostics after changing a property or
expression. LSP tests check unsaved edits in both default and project modes.
Bindings can read `Workspace::custom_rules()` and use `CustomRule::category()`
to distinguish `xpath` from `regex`. The Node binding pinned to aplint 0.10.4
needs to use this category and the corresponding documentation link when updated.

### Reproduce the comparison

Use PMD 7.23.0 with Java and Python 3, then run the following from the repository root.

```sh
cargo build --release
python scripts/compare_xpath.py --aplint target/release/aplint --pmd pmd
cargo bench --bench lint -- xpath
```

### Pre-release measurements

Local Windows ARM64 builds of v0.10.4 and commit `58c9059` used Rust 1.95.0 and
`cargo build --locked --release`. Times are medians of 31 fresh processes per
case after three warmups, alternating execution order. The check used one
small class with one debug call, AL401, JSON output and no result cache.

| Measurement | v0.10.4 | XPath candidate |
| --- | ---: | ---: |
| Executable size | 7,388,672 bytes | 7,552,512 bytes |
| `--version` | 77.15 ms | 77.67 ms |
| Check without XPath | 79.33 ms | 76.29 ms |
| Check with one XPath rule | N/A | 78.60 ms |
| Check with ten XPath rules | N/A | 80.63 ms |

These are local startup observations. The small timing differences may reflect
machine noise. Use the in-memory benchmark for traversal costs.

### Parity and migration coverage

The comparison generates PMD XML and migrates it to TOML for a synthetic Apex
class and trigger. It checks file names, rule names, rendered messages, severities and starting positions, including nested
classes, constructors, property accessors, static initializers and test annotations.
All 553 findings matched across 78 rules on Windows ARM64.

| Public sample | Initial subset | Expanded predicates | Declaration context | Methods and siblings | Typed properties | Patterns | Messages | SOQL and strings |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| Distinct expressions accepted out of 121 | 6 | 16 | 23 | 28 | 29 | 35 | 35 | 41 |
| Inline Apex definitions imported out of 152 | 6 | 18 | 25 | 34 | 35 | 36 | 40 | 46 |

The grammar accepts expressions from 53 definitions, including
`RequireExplicitSharing` with its Boolean `reportInTestClasses` property. Of these,
six use legacy classes and one has an invalid rule ID. Migration skips those
seven definitions. In the earlier declaration-context comparison, the 25 imported
definitions were combined with source-specific name prefixes and run on three
controlled fixtures covering test classes, REST endpoints and selector naming.
All 25 fired and all 42 findings matched. This does not establish parity on the
original projects.

The in-memory benchmark compares a fixed built-in rule with zero, one or ten XPath
rules on the same class. Parsing is timed, configuration loading is excluded.

## Current behavior

[Migration](migration.md#custom-pmd-xpath-rules) resolves built-in references by
`ref` and converts supported inline Apex definitions to `[[xpath]]` tables.
Skipped definitions produce warnings even when a mixed file yields valid TOML.
Entirely unsupported rulesets fail without writing a configuration.

[PMD 7 uses XPath 3.1](https://docs.pmd-code.org/pmd-doc-7.23.0/pmd_userdocs_extending_writing_xpath_rules.html)
over a language-specific tree with typed attributes, rule variables and extension
functions. Custom Java rules, external ruleset resolution and XPath-based suppression
properties are separate compatibility problems.

## Public sample

The [source list](#pinned-rulesets) contains **152 inline definitions in 20 files from
17 repositories**, with **121 distinct expressions**. This is a purposive sample from
GitHub code search for `XPathRule "apex" extension:xml`. It includes related projects
and older rules, so percentages would not estimate adoption or PMD 7 compatibility.

| Class after `net.sourceforge.pmd.lang.` | Label | Definitions |
| --- | --- | ---: |
| `rule.xpath.XPathRule` | Current | 132 |
| `apex.rule.ApexXPathRule` | Apex | 15 |
| `rule.XPathRule` | Generic | 5 |

The current class accounts for 105 distinct expressions. Sixteen definitions across
the sample set a `version` property. Report legacy classes and version requests for
review before attempting any conversion. A class name alone cannot establish dialect.

### Expression inventory

Counts below are lexical signals per distinct expression. A query can contribute to
multiple rows. Comments and strings can contain matches. A dollar sign can even be a
regex anchor, so it is insufficient evidence for a variable binding.

| Signal | Count | Implication |
| --- | ---: | --- |
| `@` | 112 | Attribute values and missing attributes need parity tests |
| `lower-case(` | 70 | Plain XPath 1.0 lacks this standard function |
| `not(` | 51 | Test empty sequences and booleans |
| `::` | 49 | Preserve axes, parents and document order |
| `@Image` | 45 | Define image per node kind |
| `//MethodCallExpression` | 38 | Good initial node family |
| `@FullMethodName` | 34 | Reconstruct qualified calls |
| `ancestor::` | 29 | Preserve enclosing method and class structure |
| `@Name` | 26 | Include annotations |
| `count(` | 22 | Exact child counts matter |
| `matches(` | 19 | Check XPath regex dialect and flags |
| `preceding-sibling::` | 7 | Preserve sibling order and synthetic nodes |

Five expressions fit a particularly small first test case, a single
`//MethodCallExpression` predicate comparing `@FullMethodName` or
`lower-case(@FullMethodName)` with a single-quoted literal. This is a fixture target,
not a coverage estimate. Other definitions include local bindings, quantified
expressions and user properties such as `minConditions` and `controllerPattern`.

## Mapping the Apex tree

Run `cargo run --example dump_ast -- Probe.cls` with this input.

```apex
public class Probe { @IsTest static void go() { System.debug('x'); } }
```

The local dump places a `method_invocation` at line 1, column 49. Its object is
`System`, name is `debug` and its `argument_list` contains a string. PMD's
[method call implementation](https://github.com/pmd/pmd/blob/pmd_releases/7.23.0/pmd-apex/src/main/java/net/sourceforge/pmd/lang/apex/ast/ASTMethodCallExpression.java)
joins receiver components and the method name. Renaming tree-sitter nodes alone
would leave `@FullMethodName` missing.

| PMD target | tree-sitter starting point | Validate against PMD |
| --- | --- | --- |
| `MethodCallExpression` | `method_invocation` | MethodName, FullMethodName, argument count, receiver children and span |
| `UserClass`, `Method` | `class_declaration`, `method_declaration` | SimpleName, Image, nested classes and constructors |
| `ModifierNode`, `Annotation` | `modifiers`, `annotation` | Implicit modifiers, Test, Name and boolean types |
| `BlockStatement` | `block` and single-statement bodies | CurlyBrace, child positions and empty blocks |
| `LiteralExpression`, `VariableExpression` | Literal kinds and identifiers in context | Image, literal type, references and escaping |

Treat each mapping as provisional until PMD yields the same selected nodes and source
ranges. A string containing `false` can be truthy where a typed boolean is false.
A fabricated XML attribute for a source offset would also change `@*` queries. Keep
source spans in a side table keyed by node identity.

## Evaluator experiment

| Candidate | Decision |
| --- | --- |
| [xee-xpath 0.1.5](https://docs.rs/xee-xpath/0.1.5/xee_xpath/) (MIT) | Prototype XPath 3.1. Validate stack use, typed attributes, variable binding and node identity first. |
| [xpath 0.2.1](https://docs.rs/crate/xpath/0.2.1) (MIT or Apache-2.0) | Convenient roxmltree integration but XPath 1.0 and a declared Rust 1.88 minimum conflict with this use case and aplint's 1.85 floor. |
| Restricted native matcher | Fallback for a documented grammar if general evaluation proves too expensive. Parse expressions and reject everything outside the grammar. |

An isolated debug build on Windows ARM64 with Rust 1.95 used
`xee-xpath = "=0.1.5"` and `Queries::default()`. The probe loaded this synthetic XML
into `Documents` and checked that the expression returned the string `1`.

```xml
<UserClass><Method><MethodCallExpression FullMethodName="System.debug"/></Method></UserClass>
```

```xpath
string(count(//MethodCallExpression[
  matches(lower-case(@FullMethodName), '^system[.]debug$') and ancestor::Method
]))
```

Next, compile the sorted distinct strings with `queries.one(expr, |_, _| Ok(()))`
without executing the public queries. The default main thread overflowed its stack.
A worker with a 32 MiB stack completed all 121 attempts. **113 compiled** and eight
returned `XPST0008` with no external variable declarations. The eight reference
`minConditions`, `allowedSubdomains`, `strictMode`, `reportInTestClasses`,
`controllerPattern`, `suffixes`, `allowedNames` and `allowedNumbers`.

For a static binding check, wrap each affected query with
`let $property := () return (EXPRESSION)` for each referenced rule property.
`NoSingleLetterVariableName` needs both `allowedNames` and `reportInTestClasses`.
All 121 compiled with these placeholders. Actual evaluation requires properly typed
values. The general evaluator probe performed no PMD finding comparison.

### Stack and compilation follow-up

Repeating the unmodified query probe on Windows ARM64 with explicit worker stacks
isolated a debug overflow to `PreferNullCoalescingOverTernary` in the pinned
dschach ruleset. That expression alone reproduced it at 1 MiB. Its nested predicates
and local bindings make it a useful regression case. The exact cause is still open.

| Build | Worker stack | Result across the sample |
| --- | --- | --- |
| Debug | 1 MiB | Stack overflow during compilation |
| Debug | 2 MiB | 113 compiled, eight binding errors |
| Release | 1 and 2 MiB | 113 compiled, eight binding errors at each size |

Five fresh release processes at 1 MiB took 561 to 1,075 ms each (median 1,062 ms)
with stdout and stderr captured. This includes startup, the synthetic check, reading
the JSON corpus, logging and compiling all 121 expressions on a shared machine.
It measures neither per-file execution nor aplint startup. Reuse compiled queries
across files and benchmark that path explicitly.

**Do not ship this evaluator yet.** Passing this finite sample in release mode
does not establish a safe stack bound. Test the full dependency graph on Rust 1.85
and enforce input, recursion and execution limits before accepting workspace rules. Restrict document and resource access to the current
in-memory tree and reject unsupported functions. Measure a materialized tree first.
The high-level API uses its own document store, so verify support for custom node
backends before committing to a lazy view.

## Proposed delivery order

1. **Migration warnings (implemented).** Mixed previews preserve supported built-ins.
   Tests cover XML namespaces, CDATA, attribute values, duplicate names and XPath-only
   rulesets. Before XPath conversion, migration produced individual
   warnings for all 152 Apex and 51 XML XPath rules. The importer never loads
   Java classes or fetches external rulesets.
2. **Method call comparison (implemented).** Run the pinned PMD comparison above.
   Expand the fixture for new predicates and inspect PMD node dumps for disagreements.
3. **XML migration (implemented for supported selectors).** The importer uses the same compiler
   as handwritten TOML. Across the 20 pinned rulesets it imported 46 supported
   definitions and warned for the remaining 106 Apex and 51 XML XPath rules.
4. **Integration and expansion.** The current implementation shares the Apex tree,
   suppression logic, selectors, cache and SARIF reporting. Expand result nodes and functions
   in measured batches.
5. **Follow-up measurements.** Measure peak memory, warm cache and editor latency
   on larger projects. Track unsupported definitions, mismatched findings
   and parse failures separately. Keep unsupported rules visible in migration output
   and fail explicitly for invalid enabled rules.

Example for the first differential test, independent of the sampled projects.

```xpath
//MethodCallExpression[lower-case(@FullMethodName) = 'system.debug']
```

## Pinned rulesets

To reproduce the inventory, parse each linked XML file namespace-aware and ignore
XML comments. Select `rule` elements with `language="apex"` and one of the three
classes above. Read the `xpath` property from its value attribute or concatenated
text including CDATA. Strip outer whitespace, retain internal whitespace and deduplicate
by exact expression text across files. For token counts, count each expression once per
signal. Match complete attribute and function names, allowing whitespace before the
opening parenthesis. The links pin the observed revisions. Keep third-party rules out
of distributed binaries and use original test fixtures.

| Repository and file | Definitions | Class |
| --- | ---: | --- |
| [JVB-Consulting/kerndx / kerndx-framework-ruleset.xml](https://github.com/JVB-Consulting/kerndx/blob/85fd3cd62ec4c57b1e422073b2098aba619551ec/scanner/kerndx-framework-ruleset.xml) | 7 | Current |
| [JVB-Consulting/kerndx / kerndx-hygiene-ruleset.xml](https://github.com/JVB-Consulting/kerndx/blob/85fd3cd62ec4c57b1e422073b2098aba619551ec/scanner/kerndx-hygiene-ruleset.xml) | 6 | Current |
| [JVB-Consulting/kerndx / kerndx-pmd-ruleset.xml](https://github.com/JVB-Consulting/kerndx/blob/85fd3cd62ec4c57b1e422073b2098aba619551ec/scanner/kerndx-pmd-ruleset.xml) | 28 | Current |
| [JVB-Consulting/kerndx / subscriber-naming-pmd-ruleset.xml](https://github.com/JVB-Consulting/kerndx/blob/85fd3cd62ec4c57b1e422073b2098aba619551ec/scanner/subscriber-naming-pmd-ruleset.xml) | 3 | Current |
| [VeritechConsulting/veritech-trigger-framework / veritech-ruleset.xml](https://github.com/VeritechConsulting/veritech-trigger-framework/blob/cf83d9dc4defd0496f1b1dcd96c4a6196c843104/.pmd/veritech-ruleset.xml) | 4 | Current |
| [aquivalabs/my-org-butler / pmd-ruleset.xml](https://github.com/aquivalabs/my-org-butler/blob/9824dbf69f4bfe82a89498e6ade1a99e2c9c9061/pmd-ruleset.xml) | 15 | Current |
| [beyond-the-cloud-dev/async-lib / ruleset.xml](https://github.com/beyond-the-cloud-dev/async-lib/blob/f0964ec95bca920154900c73a0aa453715fbd0a8/dev/pmd/ruleset.xml) | 4 | Current |
| [dschach/salesforce-trigger-framework / pmd-custom-rules-apex.xml](https://github.com/dschach/salesforce-trigger-framework/blob/0567119ae7140cf32dfb84e3608cee3350ba1411/config/pmd/pmd-custom-rules-apex.xml) | 36 | Current |
| [geksiong/sf-project-nexus-core / nexus-apex-rules.xml](https://github.com/geksiong/sf-project-nexus-core/blob/010d055ef5695d127e239fd2eaf34bd30f7e01ea/config/pmd/nexus-apex-rules.xml) | 7 | Current |
| [gscloudsolutions/GS-Apex-Mocking-Framework / pmd-apex-ruleset.xml](https://github.com/gscloudsolutions/GS-Apex-Mocking-Framework/blob/1afaf6294db0b06bb8219540cd449c7d6194205d/config/pmd-apex-ruleset.xml) | 12 | Apex |
| [hutte-recipes/hutte-project-template / ruleset.xml](https://github.com/hutte-recipes/hutte-project-template/blob/06a78abc19e2b56f0a272d69280717d1fb4d935a/config/pmd/ruleset.xml) | 3 | Current |
| [navikt/crm-workflows-base / annotationrules.xml](https://github.com/navikt/crm-workflows-base/blob/87f218d5963c367418d94d2c73a619ce5c339f5d/pmd-rules/category/apex/annotationrules.xml) | 1 | Current |
| [rsoesemann/apex-domainbuilder / ruleset.xml](https://github.com/rsoesemann/apex-domainbuilder/blob/26ca2d52c7c5799d795c9bef089de80096a42159/ruleset.xml) | 1 | Current |
| [rsoesemann/apex-langchain / custom.xml](https://github.com/rsoesemann/apex-langchain/blob/44275ed2618cff9b1dc1b6e826805d5865b60bc7/pmd/category/apex/custom.xml) | 3 | Generic |
| [rsoesemann/apex-unified-logging / ruleset.xml](https://github.com/rsoesemann/apex-unified-logging/blob/205df22da3a7dae907403d11180d7628032a2349/ruleset.xml) | 1 | Apex |
| [rsoesemann/app-setup / ruleset.xml](https://github.com/rsoesemann/app-setup/blob/aae40790f54124d48020c39156bb9bc33368f5be/ruleset.xml) | 9 | Current |
| [rsoesemann/salesforce-isv-cockpit / ruleset.xml](https://github.com/rsoesemann/salesforce-isv-cockpit/blob/d38f5f1d57a02d3f8ffc5d1144058c75849b4d10/ruleset.xml) | 2 | Generic |
| [rsoesemann/salesforce-recipes / ruleset.xml](https://github.com/rsoesemann/salesforce-recipes/blob/c94fa13af8053cd8c5a1c4c04fa811f88d0f345c/ruleset.xml) | 1 | Apex |
| [rsoesemann/sobject-work-queue / ruleset.xml](https://github.com/rsoesemann/sobject-work-queue/blob/9215634878201ecbcef9300193b9e76d456e8732/ruleset.xml) | 1 | Apex |
| [rsoesemann/unhappy-soup / ruleset.xml](https://github.com/rsoesemann/unhappy-soup/blob/ab0f82ad84a9b15a1a7142a8888443585ca95af1/ruleset.xml) | 8 | Current |

[Back to roadmap](roadmap.md)
