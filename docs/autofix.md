# Safe autofixes

Start from a clean working tree. Inspect the proposed changes before writing files.

```sh
aplint rules --fixable
aplint check force-app --diff
aplint check force-app --fix
```

| Option | Output and exit status |
| --- | --- |
| `rules --fixable` | Lists selected rules that can offer an edit. Individual findings may be skipped. |
| `check --diff` | Prints a unified diff without writing files. Returns 1 for a nonempty diff and 0 for no proposed edits. |
| `check --fix` | Applies validated changes and reports remaining findings using the requested output format. Returns 1 for remaining findings and 0 for a clean scan. |

Use `--exit-zero` to allow findings or proposed changes in CI. Errors still fail the command. Preview and write modes are mutually exclusive. Run baseline generation separately. Preview uses its own output format.

## Supported changes

- **AL103** replaces the legacy `testMethod` modifier with a leading `@IsTest` on parameterless static void methods with a body. It accepts optional public or private visibility and skips other annotations, conflicting modifiers and comments within the modifiers.
- **AL108** removes an unused local such as `Integer scratch;` only when it stands alone on a line in a block. The fixer skips initializers (including `null`), modifiers, loop headers, comments and combined declarations. It also skips blocks containing calls named `query`, `countQuery`, `getQueryLocator` or `search` because dynamic queries can bind names assembled elsewhere. When AL108 flags an uninitialized variable in a combined declaration, AL207 leaves the declaration intact so a second pass cannot delete it.
- **AL207** splits a single-line local declaration on its own line inside a block. For example, `Integer a = first(), b = a;` becomes `Integer a = first();` followed by `Integer b = a;` on the next line. It preserves indentation, line endings and initializer order. Fields, loop headers, modifiers, comments and multiline declarations stay manual.
- **AL203 and AL204** wrap unbraced `if` and `else` branches. A shared finding gets one pair of braces. Selecting only AL203 leaves bare `else` branches alone. Both rules preserve `else if` chains.
- **AL205 and AL206** wrap the bodies of ordinary and enhanced `for` loops and `while` loops.
- **AL212, AnnotationsNamingConventions** changes only the case of a recognized Apex annotation name. For example, `@istest(SeeAllData=false)` becomes `@IsTest(SeeAllData=false)`.
- **AL901, NoTrailingWhitespace** removes spaces and tabs at the end of nonblank Apex lines. It also deletes reported extra blank lines, including whitespace-only lines. The first blank line in a run stays in place.
- **AL902, NoMixedIndentation** converts mixed prefixes on nonblank Apex lines when you configure both settings below. The fixer leaves uniform indentation alone.

Both whitespace fixes skip comment lines and multiline string content. They preserve the line endings of retained lines and whether the file ends in a newline.

### Mixed indentation

Set the project's tab stops and preferred indentation in `aplint.toml`. Without these settings AL902 still reports mixed indentation.

```toml
[rules.NoMixedIndentation]
indentStyle = "spaces"
tabWidth = 4
```

Each tab advances to the next tab stop. With the example above, a space followed by a tab becomes four spaces. A tab followed by a space becomes five. With `indentStyle = "tabs"`, the fixer skips prefixes that would require partial tabs to preserve alignment. Choose a `tabWidth` from 1 to 255.

### Brace fixes

Preview just the four brace rules with `aplint check force-app --select AL203,AL204,AL205,AL206 --diff`.

```diff
-if (ready) run(); else waitForInput();
+if (ready) { run(); } else { waitForInput(); }
-for (Account a : accounts) if (a.Active__c) process(a);
+for (Account a : accounts) { if (a.Active__c) { process(a); } }
```

Braces stay on the existing statement lines. The planner skips empty bodies, local declarations and bodies preceded by a comment between the header and the statement. It preserves trailing comments and checks that each new block contains exactly the original statement, including the original association of nested `else` branches. If two rules flag the same branch, suppress both to leave it unbraced.

To limit edits to annotation casing, run `aplint check force-app --select AL212 --fix`. Selection limits the checks used to validate edits as well. Run a full check before committing.

## Safety checks

Only findings remaining after suppressions, per-file ignores, manifest and baseline filtering are eligible. The planner skips symbolic links and files with Apex parse errors. It merges identical edits, rejects overlapping edits and compares syntax tree structure before and after. It discards a file's changes if rechecking it introduces a new selected finding, including a previously baselined finding on an edited line.

The writer checks the original bytes and permissions before replacing each file through a temporary file in the same directory. A write error can leave previously updated files in place. Review the working tree after an error. An empty diff can still leave findings that require manual changes.

See the [fixability audit](fixability.md) for the rationale and the [Rust API](rust-api.md#preview-and-apply-fixes) for programmatic access.

[Back to the documentation index](../README.md#documentation)
