---
name: verify
description: Build, lint, and test aplint. Use before committing, before opening a PR, after changing src/ or tests/, or when asked to run tests, benches, mutation testing, or the PMD comparison.
metadata:
  internal: true
---

# Verifying changes

CONTRIBUTING.md has the human-facing version of these steps. When a rule here
changes, update it there too.

Run these the way CI does:

```bash
cargo fmt --all --check
cargo clippy --all-targets --all-features --workspace -- -D warnings
cargo test --all-features --workspace          # CI uses cargo nextest run
RUSTDOCFLAGS="-D warnings" cargo doc --no-deps --document-private-items --all-features --workspace --examples
```

- `tests/rules.rs` lints every file in `tests/fixtures/rules/` with only the
  rule its name starts with and compares against `// expect: ALxxx` markers.
  It also fails if any rule lacks a fixture with an expected finding.
- `tests/cli.rs`: suppressions, selectors, rule metadata invariants, and
  `tests/fixtures/Clean.cls` (must stay free of findings under all rules).

## Benches

```bash
cargo bench --bench lint                    # parse, all rules, per category
cargo bench --bench lint -- lint_category   # filter
```

Each size pair (50 / 100 methods) should scale about 2x; more means a rule
does work that grows faster than the input.

## Real code and PMD

`scripts/compare.sh` clones the projects in `scripts/corpus.txt`, runs aplint
and PMD (limited to aplint's rules), and writes `compare-out/summary.md` with
speed and per-rule parity. Needs Java 17+, hyperfine and python3. Without
Java, a quick false-positive check is:

```bash
cargo build --release
./target/release/aplint check <path-to-apex-project> --select AL601 --exit-zero
```

## Flows and Flow Scanner

`scripts/compare-flows.sh` clones the projects in `scripts/flow-corpus.txt`,
generates subflow projects (`scripts/gen_subflow_cycles.py`), runs aplint's
flow rules and Code Analyzer's Flow Scanner (`npm pack` of
`@salesforce/code-analyzer-flow-engine`, pinned by `ENGINE_VERSION`), and
writes `compare-flows-out/summary.md`. `scripts/flow_parity.py` compares
findings as sets, drops flows Flow Scanner fails on, and counts documented
differences as "explained" (merge-field uses in code, single findings in
`scripts/flow-parity-known.txt`); anything listed under unexplained
differences needs a look. Flow Scanner is not fully stable: a few results
change with the folder a project is in or the queries run, so add an entry to
the known file only after checking aplint's finding is right. Needs python3, npm and hyperfine; on Windows set
`PYTHON=python` and `CORPUS` to a list without `code-analyzer-core` (paths
too long for Windows).

## Mutation testing

```bash
cargo install cargo-mutants
git diff origin/main > /tmp/pr.diff && cargo mutants --in-diff /tmp/pr.diff
```

Config is in `.cargo/mutants.toml`; reports go to `mutants.out/`.
