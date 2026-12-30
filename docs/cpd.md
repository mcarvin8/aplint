# Duplicate code detection

Run `aplint cpd force-app` to find repeated blocks within and across Apex classes
and triggers. The default minimum is 100 tokens. Lower it to catch shorter copies.

```sh
aplint cpd force-app --language all --format json --exit-zero > duplicates.json
aplint cpd force-app --minimum-tokens 60
aplint cpd force-app --language html --minimum-tokens 25
aplint cpd force-app --language visualforce --manifest package.xml
aplint cpd force-app --language xml --format json
aplint cpd force-app --language javascript
aplint cpd force-app --language typescript --format json
aplint cpd force-app --manifest package.xml --format json --exit-zero > duplicates.json
```

Use `--language all` for one combined report. APLint walks the input paths once
and processes each language separately. A JavaScript file cannot match a
TypeScript file, even if the source is identical. The same minimum token count
and manifest apply to every language. Any duplicate group triggers exit code 1
unless you pass `--exit-zero`.

To scan just one language, choose a value below.

| Language | File extensions |
| --- | --- |
| `apex` (default) | `.cls`, `.trigger` |
| `javascript` or `js` | `.js`, `.cjs`, `.mjs` |
| `typescript` or `ts` | `.ts`, including `.d.ts` |
| `html` | `.html`, `.htm`, `.xhtml`, `.xht`, `.shtml`, `.cmp` |
| `visualforce` | `.page`, `.component` |
| `xml` | `.xml`, including `*-meta.xml` |

Script scans include files outside Lightning bundles, such as static resources.
Narrow the paths or exclude vendored code if you only want application sources.
With `--manifest`, only files recognized as members of selected Lightning bundles
are eligible for script matches. For HTML scans, a manifest selects `.html`
templates in named LWC bundles and matching `.cmp` files in Aura bundles.

A finding exits with status 1. Use `--exit-zero` to collect a report without
failing CI on duplicates. Invalid arguments and scan failures still fail the run.
See `aplint cpd --help` for file and configuration options.

Directory discovery respects ignore files and the project's `exclude` patterns.
A manifest restricts **all** occurrences to the selected members. Scan the full
workspace to compare a changed class with unchanged code outside the manifest.
Repeating an input path does not create extra copies.

## What counts as a copy

### Apex, JavaScript and TypeScript

Whitespace and comments between tokens are ignored. Apex tokens are compared
case-insensitively, including string literals. Renaming a variable or changing
a number can split a match. JavaScript and TypeScript preserve identifier and
literal case. The two scanners follow different PMD token conventions. For
example, JavaScript counts `=>` as two tokens and a template literal as one.
TypeScript counts `=>` as one and tokenizes template text and interpolations.
Regular expression literals use the preceding token to distinguish them from
division. Ambiguous slash contexts and nested JavaScript templates can produce
different boundaries from PMD.

To omit generated code, surround it with
`// CPD-OFF` and `// CPD-ON` comments. Suppression ends at the file boundary.

### HTML and Aura markup

HTML follows PMD's node-based counting. A nonempty file starts with a document
token. Opening and closing tag names are separate, case-sensitive tokens.
Each tag spans all its attributes, but their values do not affect matching.
For example, `<button onclick={save}>Go</button>` and
`<button onclick={send}>Go</button>` both yield the same four tokens when
scanned as standalone files.

Text between tags counts, including indentation. Each comment counts as one
placeholder regardless of its contents. HTML comments do not toggle CPD
suppression. Inline script and style bodies are raw text. APLint decodes
numeric references and the common named entities `amp`, `lt`, `gt`, `quot`,
`apos` and `nbsp`. Other entities and malformed markup may differ from PMD.
Source ranges follow the original text, including trailing newlines.

### Visualforce

Use `--language visualforce` to compare pages and components together.
A manifest selects them by file stem under `ApexPage` and `ApexComponent`,
respectively. A page and a component with the same name are separate members.
These selections apply to CPD and leave ordinary lint manifest warnings unchanged.

Visualforce counts tag delimiters, attribute names, quotes and values separately.
It also splits merge expressions such as `{!Account.Name}` into tokens.
A changed field reference can break a match. Whitespace-only text between tags
is ignored. Comment and CDATA contents count character by character, so long
copied comments can reach the threshold. Incomplete markup and inline scripts
can produce findings in files that PMD skips on lexical errors.

### XML metadata

Use `aplint cpd force-app --language xml` to compare all XML files, including
Flow, permission set and object metadata. Repeated XML declarations and common
Salesforce boilerplate can contribute to a match. Raise `--minimum-tokens` to
focus on longer blocks.

XML preserves case, quoted attribute values, and text between tags, including
indentation. Spaces separating attributes are ignored. Each comment, CDATA
section and entity reference in text counts as a single token. The scanner
skips document type declarations and never loads external entities. A trailing
newline can move the exclusive end to column one of the next line.

With `--manifest`, XML scans include sidecars of selected Apex classes, triggers,
Flows, Lightning bundles, Visualforce pages and components. The matching source
file need not exist. For other metadata types, such as permission sets, pass a
directory directly without a manifest.

## Reading the report

Each JSON array entry has a `tokens` count and a `locations` array. With
`--language all` each entry also includes `language` with the full lowercase
name, such as `"javascript"`. Single-language reports omit that field. Each location
includes `path`, `start_line`, `start_column`, `end_line` and `end_column`.
Lines and Unicode character columns start at one. The end is exclusive.
Groups are ordered longest first, then by first occurrence.

The matcher reports maximal shared sequences and keeps non-overlapping
occurrences in source order within each group. A shorter sequence shared by
more locations can overlap a longer group. PMD can split a group into pairs
or choose different boundaries, especially in repetitive test code. Compare
the highlighted code when evaluating differences in report totals.

## Scope

This standalone command supports the six languages listed by
[Salesforce Code Analyzer CPD](https://developer.salesforce.com/docs/platform/salesforce-code-analyzer/guide/engine-cpd.html).
Its lexical scanner can process fragments and does not validate syntax.
It does not read Code Analyzer engine settings. Lint rule selection, baselines,
and inline lint suppressions apply to `aplint check` separately.
Rust callers can use `aplint::cpd::scan_all` for a list of `LanguageDuplicate`
values, each with a `language` and a `group`. For one language, pass a
`cpd::Language` to `aplint::cpd::scan` or continue to use
`aplint::cpd::apex` for Apex scans.
