# Contribution guidelines

First off, thank you for considering contributing to aplint.

If your contribution is not straightforward, please first discuss the change you
wish to make by creating a new issue before making the change.

## Reporting issues

Before reporting an issue on the
[issue tracker](https://github.com/mcarvin8/aplint/issues),
please check that it has not already been reported by searching for some related
keywords.

## Pull requests

Try to do one pull request per change.

### Releasing

Releases and changelog generation are automated using release-plz.

To ensure your changes are properly categorized in the changelog, please follow
[conventional commit messages](https://www.conventionalcommits.org/en/v1.0.0/).

### CI/CD and code coverage

All pull requests run automated checks:

- The test suite runs via `cargo-nextest` with all features on Ubuntu, Windows,
  and macOS. Doctests are run separately with `cargo test --doc` since nextest
  does not support them.
- Ubuntu also generates coverage using cargo-llvm-cov and uploads the report to
  Codecov.
- Rustfmt checks formatting with `cargo fmt --all --check`.
- Clippy runs with `cargo clippy --all-targets --all-features --workspace -- -D warnings`.
- Documentation builds with warnings denied using `cargo doc`.
- A RustSec audit runs on pull requests, dependency changes, and a daily schedule.
- Mutation testing runs via `cargo-mutants` against the lines changed by the
  pull request. If the diff only touches `#[cfg(test)] mod tests` blocks (a
  common shape for PRs that close coverage gaps), the workflow falls back to
  mutating every changed Rust file in full so the new tests get a chance to
  kill the existing surviving mutants. A full-suite run is available on
  demand via the `Mutation Testing` workflow's `workflow_dispatch` trigger.

Releases are automated after changes land on `main`:

- release-plz publishes crate releases and opens release PRs for version and
  changelog updates.
- Published GitHub releases trigger binary artifact uploads for macOS, Linux,
  and Windows targets.

You can optionally run this command locally to run tests and generate coverage:

```bash
cargo llvm-cov --all-features --workspace --lcov --output-path lcov.info --ignore-filename-regex 'main\.rs' nextest
```

## Developing

### Set up

This is no different than other Rust projects.

```shell
git clone https://github.com/mcarvin8/aplint
cd aplint
cargo nextest run --all-features --workspace
```

## Testing

Run all tests (install `cargo-nextest` first):

```bash
cargo nextest run --all-features --workspace
```

- **Rule fixtures** - `tests/rules.rs` lints each file in
  `tests/fixtures/rules/` (named `ALxxx.cls` or `ALxxx_<variant>.cls`, or
  `AL7xx.flow-meta.xml` for flow rules) with that one rule and checks the
  findings against `// expect: ALxxx` (`<!-- expect: AL7xx -->`) markers.
  Every rule needs at least one fixture with an expected finding.
- **Integration tests** - `tests/cli.rs` covers suppressions, rule selectors,
  rule metadata, and a clean fixture that must produce no findings.

## Adding a rule

1. Use the exact PMD rule name and category, and the next free code in the
   category's range (`AL1xx` best practices ... `AL6xx` security,
   `AL8xx` documentation).
2. Add `src/rules/<category>/<snake_name>.rs` implementing `Rule`, and register
   it in that category's `mod.rs`. `cargo run --example dump_ast -- Foo.cls`
   prints the tree-sitter node kinds and fields you'll match on.
3. Add a fixture under `tests/fixtures/rules/` and a row in the README table.

## Performance

- `cargo bench --bench lint` runs the CPU benchmarks that CodSpeed tracks on
  every PR (`bench.yml`).
- `scripts/compare.sh` compares speed and findings with PMD on real projects
  (`compare.yml`). It needs Java 17+, hyperfine and python3.
- `scripts/compare-flows.sh` does the same for flow rules against Code
  Analyzer's Flow Scanner (`compare.yml`, job `flow-scanner`). It needs
  python3, npm and hyperfine.

CodSpeed fails a PR on a regression of about 10%. In rules that visit many
nodes:

- `Node::parent()` searches down from the root, so it is slow under wide
  class bodies; pass the context down or use `child_with_descendant`.
- `Node::kind()` measures and checks the name string on every call; in a
  walk over every node, use `FastKind::k()` (in `helpers.rs`).
- `Node::walk()` allocates a cursor; a recursive walk can reuse a pool of
  cursors with `TreeCursor::reset`.
- A cheap text check on the source (for `[`, a method name or
  `SuppressWarnings`) can skip a file before any tree walk.

## Git hooks

This repository uses cargo-husky to install a pre-commit hook from
`.cargo-husky/hooks/pre-commit`.

Before a commit is created, the hook:

- Runs `cargo fmt --all`.
- Re-stages any already-staged Rust files that were rewritten by rustfmt.
- Runs `cargo clippy --all-targets --all-features --workspace -- -D warnings`.

If formatting or Clippy fails, the commit is blocked. These checks intentionally
match the CI formatting and lint expectations.

### Useful Commands

- Build and run release version:

  ```shell
  cargo build --release && cargo run --release
  ```

- Run Clippy:

  ```shell
  cargo clippy --all-targets --all-features --workspace
  ```

- Run all tests (install `cargo-nextest` first):

  ```shell
  cargo nextest run --all-features --workspace
  ```

- Run all tests with code coverage (install cargo-llvm-cov first):

  ```shell
  cargo llvm-cov --all-features --workspace --lcov --output-path lcov.info --ignore-filename-regex 'main\.rs' nextest
  ```

- Run mutation testing locally (install `cargo-mutants` first):

  ```shell
  # Full run (long)
  cargo mutants

  # Scoped to a single file (fast)
  cargo mutants -f src/rules/security/apex_soql_injection.rs

  # Mutate only what your branch changed vs main (matches CI)
  git diff "$(git merge-base HEAD origin/main)" HEAD -- src tests > mutation.diff
  cargo mutants --in-diff mutation.diff
  ```

  Configuration lives in `.cargo/mutants.toml`. The HTML/text report is written
  to `mutants.out/` (gitignored).

  The config excludes a few function families from mutation testing:

  - `src/main.rs`, examples and benches: CLI and tooling entry points.
  - `impl Debug` / `impl Display`: pure formatting.

  If you find yourself adding similar pure-text functions, extend
  `exclude_re` in `.cargo/mutants.toml` rather than writing a snapshot
  test purely to satisfy mutation testing.

- Check to see if there are code formatting issues

  ```shell
  cargo fmt --all -- --check
  ```

- Format the code in the project

  ```shell
  cargo fmt --all
  ```
