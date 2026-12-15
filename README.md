# aplint site (GitHub Pages)

This branch is the site at <https://mcarvin8.github.io/aplint/>. It is not part of aplint's source
and has no history in common with `main`.

- `index.html`: the home page. Its text is written by hand; every number on it (version, speedups,
  rule counts) comes from the latest result.
- `rules/`: the rules table, generated in the browser from `results/rules.json` and the latest
  result's per-rule agreement.
- `benchmarks/`: speed and agreement over time, and each run's full comparison.
- `assets/site.css`: shared styles.
- `tools/collect.py`: turns the output of `scripts/compare.sh` and `scripts/compare-flows.sh` into
  `results/<date>-v<version>.json`, adds it to `results/index.json`, and copies the release's rule
  list to `results/rules.json`.
- `results/`: written by the `Benchmarks page` workflow on `main` (`.github/workflows/pages.yml`)
  after each release and weekly.

Edit the hand-written pages here when a feature ships; the workflow only touches `results/`.
