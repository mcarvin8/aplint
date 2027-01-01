# Configuration

aplint reads the nearest `aplint.toml` (or `.aplint.toml`) in the current directory or one of its parents. `--config <path>` picks a file and `--isolated` ignores config files.

Start with just the settings you want to change. For an existing PMD or Salesforce Code Analyzer setup, see [configuration migration](migration.md).

## Salesforce metadata

The ten [metadata rules](rules.md#salesforce-metadata) are off by default. Each option
asserts that the checkout contains the full set of local definitions of that type.
Leave an option out for a partial retrieval, sparse checkout or incomplete package set.

```toml
[metadata]
complete-apex-classes = true
complete-custom-objects = true
complete-custom-fields = true
complete-flows = true
```

| Inventory | References checked | Rules |
| --- | --- | --- |
| `complete-apex-classes` | Permission and profile access, Flow Apex actions, LWC Apex imports and method exposure | MD001, MD004, MD006 through MD008 |
| `complete-custom-objects` | Object permissions and LWC schema imports | MD002, MD009 |
| `complete-custom-fields` | Field permissions and direct LWC schema imports using decomposed fields | MD003, MD010 |
| `complete-flows` | Subflow calls | MD005 |

Each setting applies to every project in the scan. When projects differ in completeness,
run them separately with `--config`. Run the CLI from the directory containing `aplint.toml`
or below it. The working directory controls config discovery even if the input is elsewhere.

- `aplint rules --isolated --select metadata` lists the full metadata catalog.
- `aplint check force-app --select metadata --stats` runs only enabled metadata rules.
  If no inventory enables any of the selected rules, the CLI warns and reports zero rules.
  The warning alone does not cause a nonzero exit.
- `--select ALL` includes Lightning Locker and respects the inventory settings.
  `--isolated` ignores `aplint.toml`, so it cannot enable metadata checks.
- For pull requests, use a full checkout and a [manifest](ci.md#linting-only-what-a-pull-request-changes)
  to restrict callers. A changed target can break an unchanged caller outside the manifest.

### Package dependencies

Add `check-package-dependencies = true` under `[metadata]` to also report references to
unreachable named packages for the enabled inventory checks. A warning identifies the
target package at the caller using the same rule code as a missing target. This option
does not enable any inventory by itself.

For example, a profile in a package named `UI` can reference a class in `Core` when
`UI` lists `{"package": "Core", "versionNumber": "1.0.0.LATEST"}` in its
`packageDirectories` entry's `dependencies` array. The check follows local transitive
dependencies and recognizes package and version aliases, including IDs mapped by
`packageAliases`. It does not check version constraints or access modifiers.

See [resolution limits](compatibility.md#metadata-reference-resolution) before enabling
these checks in CI.

## Built-in rule options

The example below shows the supported options together. Copy individual tables into your file as needed. See [rule selectors](rules.md) for the available names and categories.

```toml
# Omit select for default checks. Explicit ALL includes Lightning Locker.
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

# Optional AL902 autofix policy. Both settings are required to enable edits.
[rules.NoMixedIndentation]
indentStyle = "spaces" # or "tabs"
tabWidth = 4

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

## Suppressing findings

```apex
@SuppressWarnings('PMD.AvoidDebugStatements, PMD.EmptyCatchBlock')  // class, method, constructor or field
public class Foo { }

@SuppressWarnings('PMD')            // all rules
@SuppressWarnings('aplint:AL401')   // one aplint rule

System.debug('x'); // NOPMD

// aplint-disable-next-line AL502,EmptyCatchBlock
// aplint-disable-next-line          (all rules)
```

## Custom Regex rules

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

## Custom Apex XPath rules

Add one `[[xpath]]` table per rule. This first subset runs directly on Apex syntax
trees for classes and triggers. It requires no Java installation. For example, flag
debug calls regardless of capitalization.

```toml
[[xpath]]
name = "NoDebug"
message = "Use the project logger."
severity = "warning"
expression = "//MethodCallExpression[lower-case(@FullMethodName) = 'system.debug']"
```

```sh
aplint rules --select xpath
aplint check force-app --select NoDebug
```

Use `//MethodCallExpression` alone to report every call. Add predicates to narrow the
selection. This example reports one-argument debug calls and ignores calls that
also supply a logging level.

```toml
[[xpath]]
name = "DebugNeedsLevel"
message = "Supply an explicit logging level."
expression = """
//MethodCallExpression[
  lower-case(@FullMethodName) = 'system.debug'
][@InputParametersSize = 1]
"""
```

Choose one of the debug policies above to avoid overlapping findings.

| Predicate | Example |
| --- | --- |
| Exact name or inequality | `@MethodName != 'publish'` |
| Equality with any string in a list | `lower-case(@MethodName) = ('publish', 'schedule')` |
| String functions | `starts-with(lower-case(@FullMethodName), 'system.assert')` |
| Negation and grouping | `not(contains(@MethodName, 'Test') or ends-with(@MethodName, 'Mock'))` |
| Argument count | `@InputParametersSize >= 2` |
| PMD child count | `count(*) = 2` |

- `@MethodName` matches the final identifier. `@FullMethodName` includes dotted
  identifiers, excludes `this` and stops at computed receivers. The full name of
  `make().publish()` is `publish`. Nested calls are checked independently.
- Name comparisons are case sensitive. `lower-case()` folds the attribute only.
  Quote literals with single or double quotes. Double the delimiter to escape it.
- Compare counts with nonnegative integers using `=`, `!=`, `<`, `<=`, `>` or `>=`.
  PMD includes a receiver child even on bare calls. For `debug(x)`, the input count
  is one and the child count is two. Comments do not count as arguments.
- `and` binds more tightly than `or`. Every chained predicate must pass.
  Parentheses, `not()` and navigation steps share a limit of 16 nested levels.
- Unsupported syntax such as nested sibling axes, local `let` bindings, unknown nodes, general `count()`
  paths or unsupported regex syntax rejects the entire rule. See the [audit](xpath-audit.md).
- Use a unique rule ID following the custom Regex naming conventions. The name
  `xpath` is reserved. Supply a single-line message. Severity defaults to `warning`
  and also accepts `error` or `info`.
- Use the rule name, `xpath` or `ALL` for selection and per-file ignores.
  Apex suppressions include `@SuppressWarnings('PMD.NoDebug')`, `// NOPMD`
  and `// aplint-disable-next-line NoDebug`. Findings are diagnostic-only.
- [Migrate supported PMD XML definitions](migration.md#custom-pmd-xpath-rules)
  with `aplint migrate ruleset.xml`. Review warnings and compare findings before
  retiring a check.

### Filter by enclosing declarations

Use `ancestor::UserClass` to test any enclosing class, including the outer class
of a nested type. Use `ancestor::UserClass[1]` for only the nearest class. Use
`ancestor::Method` to test the method containing a call. For example, keep debug
calls out of production code while allowing them in test classes and test methods.

```toml
[[xpath]]
name = "ProductionDebug"
message = "Use the project logger outside tests."
expression = """
//MethodCallExpression[lower-case(@FullMethodName) = 'system.debug']
  [not(ancestor::UserClass/ModifierNode[@Test=true()])]
  [not(ancestor::Method/ModifierNode[@TestOrTestSetup=true()])]
"""
```

Use `//UserClass` to report a class at its `class` keyword. A `Method` step inside
the class predicate tests direct method declarations. Nested classes are checked
independently. For example, require classes with test methods to declare `@IsTest`.

```toml
[[xpath]]
name = "MarkTestClass"
message = "Add @IsTest to the class."
expression = """
//UserClass[Method/ModifierNode[@Test=true()]]
  [not(ModifierNode/Annotation[@Name='IsTest'])]
"""
```

| Context | Supported attributes |
| --- | --- |
| `UserClass` | `@Image` or `@SimpleName` for the class name, `@Nested` |
| `Method` | `@Image`, `@Constructor`, `@StaticInitializer` |
| `ModifierNode` | `@Public`, `@Private`, `@Global`, `@Protected`, `@Static`, `@Virtual`, `@Abstract`, `@Override`, `@Test`, `@TestOrTestSetup`, `@DeprecatedTestMethod`, `@WithSharing`, `@WithoutSharing`, `@InheritedSharing` |
| `ModifierNode/Annotation` | `@Name` and `@Image` use canonical spelling for known annotations. `@RawName` preserves source spelling. |

Compare boolean attributes using `=` or `!=` with `true()` or `false()`.
A modifier node exists even without explicit modifiers. Method ancestry includes
constructors, static initializers, property accessors and the trigger body (`invoke`).
Navigation inside a predicate checks existence. An enclosing class can test for an outer
class with `ancestor::UserClass`, but cannot descend into methods again.

### XPath diagnostic messages

Messages are literal by default. Set `pmd_message = true` to use PMD formatting.

```toml
[[xpath]]
name = "TriggerNaming"
expression = "//UserTrigger[not(ends-with(@Image, $suffix))]"
pmd_message = true
message = "Rename ''{0}'' to end with ${suffix}"
properties = { suffix = "Trigger" }
```

For a trigger named `Accounts`, this reports `Rename 'Accounts' to end with Trigger`.
The matched node supplies `{0}`. Calls use the unqualified method name, annotations
use the normalized name, and returns and local declarations supply `null`.
Use double apostrophes for a literal apostrophe and `'{0}'` for literal braces
around zero. A single apostrophe starts or ends quoted text.

`${property}` inserts a declared property value. Lists render as `[One, Two]`.
Property values stay literal even when they contain braces. Unknown properties,
other argument indices and formatting directives such as `{0,number}` are unsupported.

### SOQL and string literals

```xpath
//SoqlExpression[not(matches(@Query, 'WITH\s+USER_MODE', 'i'))]
//LiteralExpression[@String=true()][starts-with(@Image, 'https://')]
//MethodCallExpression[@MethodName='log'][LiteralExpression[@String=true()][@Image='debug']]
```

`@Query` contains the inline SOQL text without the surrounding brackets or
outer whitespace. It retains casing, internal whitespace, subqueries and bind
expressions. A nested SELECT belongs to its outer query. SOSL and dynamic query
strings are outside this selector. PMD's `{0}` renders as `null` for SOQL.

Start every `LiteralExpression` step with `[@String=true()]`. The matcher
rejects broader literal selectors. `@Image` omits the quotes and preserves Apex
escape sequences. Annotation arguments and quoted query text are excluded.
Apex strings inside bind expressions are included. Within a method call,
the step checks direct string arguments, including parenthesized literals.
It skips concatenations and strings passed to nested calls.

### Pattern matching

Use `matches()` to search an attribute. Anchor the pattern with `^` and `$`
to match the whole name. The optional `i` flag ignores case.

```xpath
//UserTrigger[not(matches(@SimpleName, '^TRG_[A-Z][a-zA-Z0-9]+$'))]
//ModifierNode/Annotation[matches(@RawName, '^[a-z]')]
//UserClass[matches(@Image, 'Service$')][not(descendant::ModifierNode/Annotation[@Image='IsTest'])]
//MethodCallExpression[matches(@FullMethodName, '^System\.debug$', 'i')]
```

`//Annotation` also reports annotations. Use `@RawName` for the original spelling
and `@Image` for the normalized name. On `//UserTrigger`, both `@SimpleName` and
`@Image` refer to the trigger name. Its synthetic method remains `invoke`.

Patterns compile once using Rust regex syntax restricted to common naming
patterns. Use literal characters, ranges, groups, alternatives, repetitions,
anchors and escaped punctuation. `\s` matches XPath whitespace (space, tab,
carriage return and newline). Other flags, shorthand classes such as
`\w`, group extensions and XML Schema class subtraction are unsupported.
Check Unicode case folding and complex patterns against PMD before switching.

A pattern can be a literal, a string property, or a flat `concat()` starting
with a string and optionally joining list properties with `|`. For example,
`matches(@Image, concat('(', string-join($suffixes, '|'), ')$'), 'i')`
treats each suffix as regex syntax.

### Typed XPath properties

Declare properties on each rule. Edit the values to tune the policy without
changing its expression. Names are case sensitive and local to the rule.

```toml
[[xpath]]
name = "ReviewCalls"
message = "Review this call"
expression = "//MethodCallExpression[$enabled and @MethodName=$names and @InputParametersSize >= $minimum]"

[xpath.properties]
enabled = true
names = ["debug", "log"]
minimum = 1
```

Use a string where a quoted literal is allowed, a string array on the right
of `=` for membership, a nonnegative 32-bit signed integer for counts, or
a Boolean as a predicate or on the right of a Boolean attribute comparison.
Values are bound at compile time. A quoted `'$name'` stays literal.
Names start with an ASCII letter or underscore and can also contain digits
and hyphens. The name `xpath` is reserved. Missing bindings and type mismatches
reject the rule.

### Method and statement findings

Use `//Method` for methods, constructors, static initializers, property accessors
and trigger bodies. Ordinary method findings start at the return type.
Use `//UserTrigger/Method[@RealLoc=true()]` to select only declared trigger methods.

```xpath
//Method[count(.//ReturnStatement) > 1]
//Method[descendant::ModifierNode/Annotation[@Image='IsTest']]
//Method[preceding-sibling::Method[1][@Constructor=true()]]
//ReturnStatement[preceding-sibling::VariableDeclarationStatements]
//VariableDeclarationStatements[following-sibling::ReturnStatement]
```

Both sibling axes apply to methods within the same parent, or to returns and
local variable declarations within a block. Add `[1]` directly after the node
type to test the nearest sibling of that type. Other positions and nested sibling
axes are unsupported. Property accessors share a parent separate from class methods.

On calls, `count(./ReferenceExpression/following-sibling::*)` counts arguments
for qualified calls and yields zero for bare calls.

[Back to the documentation index](../README.md#documentation)
