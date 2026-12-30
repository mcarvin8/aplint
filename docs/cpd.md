# Duplicate Apex code

Run `aplint cpd force-app` to find repeated blocks within and across Apex classes
and triggers. The default minimum is 100 tokens. Lower it to catch shorter copies.

```sh
aplint cpd force-app --minimum-tokens 60
aplint cpd force-app --manifest package.xml --format json --exit-zero > duplicates.json
```

A finding exits with status 1. Use `--exit-zero` to collect a report without
failing CI on duplicates. Invalid arguments and scan failures still fail the run.
See `aplint cpd --help` for file and configuration options.

Directory discovery respects ignore files and the project's `exclude` patterns.
A manifest restricts **all** occurrences to the selected members. Scan the full
workspace to compare a changed class with unchanged code outside the manifest.
Repeating an input path does not create extra copies.

## What counts as a copy

Whitespace and comments between tokens are ignored. Apex tokens are compared
case-insensitively, including string literals. Renaming a variable or changing
a number can split a match. To omit generated code, surround it with
`// CPD-OFF` and `// CPD-ON` comments. Suppression ends at the file boundary.

Each JSON array entry has a `tokens` count and a `locations` array. Each location
includes `path`, `start_line`, `start_column`, `end_line` and `end_column`.
Lines and Unicode character columns start at one. The end is exclusive.
Groups are ordered longest first, then by first occurrence.

The matcher reports maximal shared sequences and keeps non-overlapping
occurrences in source order within each group. A shorter sequence shared by
more locations can overlap a longer group. PMD can split a group into pairs
or choose different boundaries, especially in repetitive test code. Compare
the highlighted code when evaluating differences in report totals.

## Scope

This standalone command covers the Apex portion of
[Salesforce Code Analyzer CPD](https://developer.salesforce.com/docs/platform/salesforce-code-analyzer/guide/engine-cpd.html).
Its lexical scanner can process fragments and does not validate syntax.
It does not read Code Analyzer engine settings. Lint rule selection, baselines,
and inline lint suppressions apply to `aplint check` separately.
Rust callers can use `aplint::cpd::apex` with a positive token threshold.
