# Language server

For VS Code, install [aplint - Salesforce Linter](https://marketplace.visualstudio.com/items?itemName=mcarvin8.aplint-vscode).
The [extension](https://github.com/mcarvin8/aplint-vscode) starts the bundled server automatically.
Try the [sandbox](https://github.com/mcarvin8/aplint-sandbox) for sample findings and fixes.

Use the native `aplint` binary with an editor that supports the Language Server Protocol (LSP).
The server analyzes the current editor buffer, including unsaved changes.

## Client settings

| Setting | Value |
| --- | --- |
| Command | `aplint` (or the absolute path to the binary) |
| Arguments | `["server"]` |
| Transport | Standard input and output |
| Workspace | One Salesforce project per server |
| Files | `*.cls`, `*.trigger`, `*.flow-meta.xml` and files targeted by your Regex rules |

For a development build, run `cargo build` and point the client at `target/debug/aplint`
(`aplint.exe` on Windows). Running `aplint server` in a terminal waits for protocol messages.
Use `aplint server --help` to inspect the options.

The server loads the nearest [configuration](configuration.md) at startup, starting at
the first workspace folder, then using the root URI or working directory if needed.
Restart the server after editing the configuration. You can pass `--config` with an
absolute path, `--isolated`, `--select` or `--ignore` as you would with `aplint check`.

## Diagnostics and fixes

Open a local Apex class with a lowercase `@istest` annotation. With AL212 enabled,
the editor should show a diagnostic at the annotation. Choose the aplint quick fix
to change it to `@IsTest`. Save the buffer when you are ready.

- The server publishes diagnostics on open and full-text changes, using UTF-16 positions.
  It ignores stale document versions and clears diagnostics on close.
- A quick fix targets a matching aplint diagnostic. Request `source.fixAll.aplint`
  to apply all eligible [safe fixes](autofix.md) to the open document.
- The server rechecks edits against the active rules before returning a workspace edit.
  It uses versioned document edits when the client supports them. Only the editor applies edits.

## Analysis scope

This version checks local file URIs one document at a time. It uses configured rule
selection, severity, exclusions, per-file ignores and suppressions. Clients select
which files to open. The server does not walk directories or apply directory-scan
ignore files, baselines or manifests.

Run `aplint check .` for project-wide checks that need the Apex index or Flow subflow
graph. The server does not build these indexes or provide completion or navigation.

[Back to the documentation index](../README.md#documentation)
