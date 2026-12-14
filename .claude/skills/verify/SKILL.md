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

## Mutation testing

```bash
cargo install cargo-mutants
git diff origin/main > /tmp/pr.diff && cargo mutants --in-diff /tmp/pr.diff
```

Config is in `.cargo/mutants.toml`; reports go to `mutants.out/`.
