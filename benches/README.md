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

The fixture is a generated class (`generate_class`), so nothing is checked in.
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
