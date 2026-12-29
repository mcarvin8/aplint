# Benchmarks

`lint.rs` is a [criterion](https://github.com/bheisler/criterion.rs) bench
using `codspeed-criterion-compat`, which behaves exactly like criterion under
`cargo bench` and reports to [CodSpeed](https://codspeed.io) under
`cargo codspeed run` (`.github/workflows/bench.yml`, every PR and push to `main`).

| Group | What it measures |
| ----- | ---------------- |
| `parse` | tree-sitter parse only |
| `lint_all_rules` | parse + every rule |
| `lint_category/<category>` | parse + one PMD category's rules, to locate a regression |
| `lwc/imports` | Static imports without semantic analysis |
| `lwc/expressions` | Component decorators, DOM queries and HTML access |
| `lwc/wire` | Wire decorators and adapter bindings |
| `lwc/lifecycle` | Public writes, reflected attributes, deprecated APIs, template children, timers and events |
| `lwc/dynamic` | Dynamic import checks, ESLint directives and GraphQL upgrades |

Run `cargo test --bench lint -- lwc` to verify the LWC cases without timing them.
For the end-to-end Code Analyzer comparison, see [LWC performance](../docs/benchmarks.md#lwc-performance).

The Apex fixture is a generated class (`generate_class`), so nothing is checked in.
`parse` and `lint_all_rules` run at 50 and 100 methods: the larger should cost
about 2× the smaller. A bigger ratio means some rule does work that grows
faster than the input.

```bash
cargo bench --bench lint
cargo bench --bench lint -- lint_category
git checkout main && cargo bench --bench lint -- --save-baseline main
git checkout -    && cargo bench --bench lint -- --baseline main
```

End-to-end speed on real projects, and the comparison with PMD, are in
`scripts/compare.sh` / `.github/workflows/compare.yml`.

## Language server

CodSpeed exercises the in-memory diagnostics and fix-all handlers on each PR.
The `bench-internals` feature exposes a test adapter only for benchmark builds.

```bash
cargo bench --bench lint --features bench-internals -- editor
cargo build --release --locked
python3 scripts/benchmark-lsp.py target/release/aplint --corpus target/lsp-corpus --output target/lsp.json
```

The Python 3.10+ client compares `aplint server` and `aplint server --project`
over stdio on the same inputs. Omit `--corpus` to run local diagnostics, code
actions, Apex and Flow probes without downloading any projects.
Use `--samples 3` for a smoke test. The default is 30 samples per operation.
The report uses nearest-rank p50 and p95 latency in milliseconds, including
client JSON processing and pipe transport. It excludes editor UI and extension startup.

- **Initialize** starts before process launch and ends at the initialize response.
  The OS file cache may already be warm. Each corpus project gets a fresh
  process per sample. Its initialize time includes any project discovery and
  indexing at startup. First diagnostics for that project measure opening its
  median-sized class, including any deferred resolution.
- **First diagnostics** measures opening an unsaved Apex file through receiving
  its versioned diagnostics. **Restart to diagnostics** includes launch and
  initialization for that same file. The probe alternates AL212 severity between
  launches and verifies the result. Shutdown and config writes are outside the timer.
- **Quick fix and fix all** reuse the open file with AL212 and AL901 enabled.
  Each response must return the expected versioned replacement.
- **Warm edits** use the 10th, 50th and 95th percentile class sizes in each
  pinned checkout. The client alternates adding and removing a trailing comment
  via full-document changes. Each sample ends at diagnostics for the sent version.
  Actions and changes discard one warm-up each. The JSON records file paths,
  sizes, revisions and initial finding counts. Use a dedicated clean corpus directory.
- **Signature and reference edits** use two unsaved Apex classes beside the
  median-sized file in each project. One workload changes a method parameter.
  The next switches calls between two methods. Project mode must move AL310
  to the newly unused method in the other class on every switch.
- **Flow cycle** uses two local AL701 fixtures. The client breaks and restores
  a subflow cycle, checking the presence or absence of AL701 on both documents
  in project mode. Single-file mode checks the edited file independently.
- **Through dependent** measures elapsed time from the same edit until the
  second document's versioned diagnostics arrive. Single-file mode has no
  dependent notification. These rows include the direct round trip.
- **Linux resident memory** samples server VmRSS after initialization and
  after opening up to 100 classes spread across the size distribution in
  a new session per project and mode. The summary shows snapshots in MiB.

The JSON keeps the existing single-file `metrics` and `projects` at the top level.
`project_mode` contains corresponding metrics and projects. Latencies are in
milliseconds and resident memory is in KiB.

The [LSP workflow](../.github/workflows/lsp-benchmark.yml) runs on published releases,
manual dispatch and PRs touching the harness, its fixtures, the importer or the
workflow. Each run validates the comparison, posts a summary and uploads
`lsp-results.json`. Only stable releases publish to the
[LSP benchmarks page](https://mcarvin8.github.io/aplint/lsp/). The import checks
the release tag, corpus, metrics and memory samples before updating the site.
