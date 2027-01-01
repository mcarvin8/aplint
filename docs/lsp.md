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
| Files | `*.cls`, `*.trigger`, `*.flow-meta.xml`, Aura scripts, `**/lwc/*/*.js`, `**/lwc/*/*.ts` and files targeted by your Regex rules |

For metadata checks, configure your client to send permission sets and profiles
(`*.permissionset-meta.xml` and `*.profile-meta.xml`), Flow XML and LWC JavaScript
and TypeScript documents. Send class, object and field files for unsaved target changes.
Client support for individual file types varies.
The server uses the file path to select the parser, including for unsaved edits.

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

By default, `aplint server` checks each open file independently. To include
other files in a trusted workspace, set your client's server arguments to
`["server", "--project"]` and restart it. Use the Salesforce project root as
the workspace folder.

```sh
aplint server --project
```

Project mode reads files during initialization for the selected rules. Larger
projects take longer to start and require more memory.

- **Apex** uses the root `sfdx-project.json` package directories, object metadata,
  Visualforce controllers and `plugins.dependencies` namespaces for UnusedMethod
  (AL310) and AvoidInterfaceAsMapKey (AL417). Without valid package directories,
  the server reads classes and triggers under the workspace root.
- **Flow** uses the workspace subflow graph for AL701 and AL708 through AL710.
- **Metadata** requires a root `sfdx-project.json` and enabled
  [inventory settings](configuration.md#salesforce-metadata). Changing an Apex class
  can refresh an open permission set, Flow and LWC import in the same session.
  The `server --project` flag alone does not assert completeness.
- **Unsaved edits** replace the corresponding disk content. When references change,
  the server rechecks open dependents across languages and publishes changed
  diagnostics at each buffer's current version. Closing a file restores the saved
  content or drops the unsaved file. Fix previews use a temporary index.
- **External changes** to closed Apex, Flow, object and field files are picked up when a client
  sends `workspace/didChangeWatchedFiles`. Otherwise restart to refresh the disk
  snapshot. Restart after changing package settings, ignore rules or Visualforce controllers.

The initial scan respects directory ignore files and configured exclusions.
Explicitly opened files use the configured rule selection, severity, exclusions,
per-file ignores and suppressions. Files outside the indexed scope still get local
checks. Only open files receive diagnostics. Run `aplint check .` for a full report,
baselines or manifest filtering. The server does not provide completion or navigation.

[Back to the documentation index](../README.md#documentation)
