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

## Regex reports

The collector separates the Regex summary appended to the Flow report by the release workflow.
It also accepts the Regex artifact directory as an optional fifth argument for a standalone report.
Older runs retain their PMD and Flow metrics. The site displays the Regex rule filter when the
release includes Regex rules and adds benchmark cards and trend points when measurements exist.

## Node CLI results

The Import Node benchmarks workflow on main reads public salesforce-comparison.json
release assets daily or on manual dispatch. It keeps one node/vX.Y.Z.json
per stable version and lists them newest first in node/index.json. The original
node/results.json link remains a snapshot of 0.1.1. Investigation notes are specific
to that version. A new benchmark case requires updating the importer schema on main.

## AppExchange Apex

The release workflow passes the pages-appexchange artifact directory in
APPEXCHANGE_OUT. The collector reads results.json and summary.md for releases
that include AppExchange rules. It uses only real projects for geometric mean
speedup and exact finding agreement. Fixture coverage validates the inventory.
Older releases omit this series and keep their original PMD rule counts.

## Fixable rules

The PMD job in `pages.yml` exports `aplint rules --isolated --fixable --format json` from
the benchmarked release when supported. The collector checks the codes against the release
catalog and adds a `fixable` array to `results/rules.json`. The rules page uses it for the
Fixable column and the `rules/#fixable` filter. A missing export preserves existing metadata
only for the same release. Older catalogs without metadata omit the column and filter.

## Language server results

The LSP benchmarks workflow on main publishes stable Linux release measurements
to lsp/vX.Y.Z.json and refreshes lsp/index.json in descending version order.
The homepage uses NPSP project-mode medians from the latest report. The LSP tab
also displays single-file latency, tail latency and RSS snapshots. The initial
0.10.3 report comes from PR #77, which tested the same released Rust sources
with the new comparison harness. Each report links to its originating run.
