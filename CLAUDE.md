# aplint

A fast Salesforce Apex linter in Rust: a single binary (`aplint check`) whose
rules mirror PMD's Apex rules by name, so results can be compared with PMD.
Flow rules (`AL7xx`) mirror Code Analyzer's Flow Scanner rules by name, with
Lightning Flow Scanner names as selector aliases (`src/rules/flow/mod.rs`).

- `src/lib.rs`: `Linter` parses a file once with tree-sitter-sfapex and walks
  the tree once; each node is dispatched only to the rules that listed its kind
  in `Meta::kinds`. `src/suppress.rs` handles `@SuppressWarnings('PMD...')`,
  `// NOPMD` and `// aplint-disable-next-line`.
- `src/rules/<category>/`: one file per rule, grouped by PMD category. Codes
  encode the category: `AL1xx` bestpractices, `AL2xx` codestyle, `AL3xx`
  design, `AL4xx` errorprone, `AL5xx` performance, `AL6xx` security, `AL8xx`
  documentation. Shared AST helpers are in `src/rules/helpers.rs`.
- `src/flow.rs`: flows (`.flow-meta.xml`) are parsed with roxmltree, not
  tree-sitter; flow rules implement `Rule::check_flow` and get a `FlowCtx`.
  `src/flow/crawl.rs` ports Flow Scanner's control-flow graph and crawl
  (`ctx.graph()`); keep it faithful to the Python, quirks included.
  `src/flow/taint.rs` ports its dataflow analysis (`ctx.taint()`) for the
  `PreventPassingUserData...` and `SameRecordUpdate` rules, following
  subflows across files (`Dataflow::build`, from `Linter::set_flows`).
  `src/flow/subflows.rs` replays its subflow call stack across files for
  `CyclicSubflow`; `main.rs` reads every flow first (`Linter::set_flows`).
- `src/config.rs`: `aplint.toml` (select/ignore, exclude, per-file-ignores,
  `[rules.<Name>]` options). Rule options live in `src/rules/options.rs` and
  reach rules through `ctx.options`.
- `src/manifest.rs`: `--manifest package.xml` scoping (ApexClass/ApexTrigger
  members, `*`).
- `src/main.rs`: CLI only (file walking, rule selection, output formats).
- `tests/fixtures/rules/ALxxx*.cls|trigger|flow-meta.xml`: per-rule fixtures
  with `// expect: ALxxx` (`<!-- expect: ALxxx -->` in flows) markers, run by
  `tests/rules.rs`.
- `benches/lint.rs`: CPU benches (CodSpeed in CI). `scripts/compare.sh`: speed
  and per-rule parity against PMD on real projects (`compare.yml`).
- `gh-pages` (orphan branch, no Rust): the site at mcarvin8.github.io/aplint. The home page is
  hand-written (its numbers come from the latest result), `rules/` and `benchmarks/` render
  `results/`. `.github/workflows/pages.yml` on `main` measures the latest release binary after each
  release and weekly and commits to `results/` there. Edit the home page there when a feature
  ships. Commit there from a clone without the cargo-husky hooks (no `Cargo.toml`).
- `cargo run --example dump_ast -- Foo.cls` prints node kinds and field names.
- Tooling: cargo, rustfmt, clippy, cargo-nextest, cargo-llvm-cov,
  cargo-mutants, cargo-husky (pre-commit: fmt + clippy), release-plz.

Commits and pull requests:

- Commit as the maintainer, not as Claude. Before the first commit in a
  session, run `git config user.name "Matt Carvin"` and
  `git config user.email "90224411+mcarvin8@users.noreply.github.com"` in the
  repo, and check `git log -1 --format='%an <%ae>'` after committing.
- Never add Claude/AI attribution (Co-Authored-By trailers, "Generated with
  Claude Code") to commits or PRs.
- Commit messages and PR titles are Conventional Commits, because release-plz
  reads them for the version bump and CHANGELOG. Wrap body lines at 100
  characters.
- Never pass `--no-verify`.

Internal skills in `.claude/skills` (`metadata.internal: true`):

- `commit`: Conventional Commits, git identity, hooks, no attribution.
- `pull-request`: PR title/description, no attribution, what CI runs.
- `verify`: fmt, clippy, tests, docs, benches, mutation testing.
- `add-rule`: how to add a lint rule and its fixture.
