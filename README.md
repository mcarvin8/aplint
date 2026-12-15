# aplint benchmarks (GitHub Pages)

This branch is the site at <https://mcarvin8.github.io/aplint/>. It is not part of aplint's source
and has no history in common with `main`.

- `index.html`: the page. It reads `results/index.json` and the result files it lists.
- `tools/collect.py`: turns the output of `scripts/compare.sh` and `scripts/compare-flows.sh` into
  `results/<date>-v<version>.json` and adds it to `results/index.json`.
- `results/`: one JSON file per run, written by the `Benchmarks page` workflow on `main`
  (`.github/workflows/pages.yml`) after each release and weekly.
