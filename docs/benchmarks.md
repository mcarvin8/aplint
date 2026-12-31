# Performance and parity

Run the commands below from the repository root. See the [Node CLI comparison](https://mcarvin8.github.io/aplint/node/) for separate startup and scan measurements.

The comparison script adds the five managed-package namespaces used by NPSP (`npe01`, `npo02`, `npe03`, `npe4`, `npe5`) to the temporary checkout for both tools.

The [benchmarks page](https://mcarvin8.github.io/aplint/benchmarks/) runs the latest release against the latest PMD (limited to the rules aplint implements) and the latest Code Analyzer Flow Scanner after each release and weekly, on GitHub-hosted `ubuntu-latest` runners, and keeps every run: wall time (hyperfine), peak memory and per-rule agreement on the projects in [`scripts/corpus.txt`](../scripts/corpus.txt) and [`scripts/flow-corpus.txt`](../scripts/flow-corpus.txt). Flow Scanner runs directly as `python -m flow_scanner`, without the `sf code-analyzer` CLI around it.

## Interpreting results

- Part of PMD's time on small projects is JVM startup, so the gap narrows on the largest project (NPSP, about 1,000 classes).
- Earlier Apex benchmarks predate the project-wide rules. Findings agreed with PMD except for `ApexAssertionsShouldIncludeMessage` (aplint also checks `System.Assert` calls) and `UnusedLocalVariable`; see [known differences](compatibility.md#other-known-differences-from-pmd).
- Flow Scanner's startup (Python and its imports) is about 0.1 s of its time on each project. On the generated subflow projects, Flow Scanner runs every flow again each time a subflow calls it, while aplint crawls each flow once.
- Flow findings are the same apart from the differences listed under [Flow rules](compatibility.md#flow-rules). The rules that follow connectors (`DbInLoop`, `UnreachableElement`) are the costly part: like Flow Scanner's, their crawl keeps each path's history, so its time grows faster than the flow on long connected flows (about 43 ms for a 600-element chain). That doesn't show on real flows.

## Continuous checks

- The [LWC parity job](lwc-audit.md#automated-parity-checks) compares findings against pinned ESLint plugins on rule fixtures and LWC Recipes. Changes to LWC rules, tests, fixtures or comparison dependencies trigger this check. The separate LWC benchmark runs on benchmark script or action changes and manual `lwc` or `all` runs.
- [`pages.yml`](../.github/workflows/pages.yml): runs the five performance comparisons with the latest release's Linux binary (not a build of `main`), the latest PMD, Flow Scanner and Regex engines, after each release and weekly, and adds the result to the [benchmarks page](https://mcarvin8.github.io/aplint/benchmarks/) (the `gh-pages` branch).
- [`bench.yml`](../.github/workflows/bench.yml): CodSpeed CPU-simulation benchmarks (`benches/lint.rs`) on every PR, compared with `main`.
- [`compare.yml`](../.github/workflows/compare.yml) runs only the comparisons affected by a pull request. Changes to `scripts/corpus.txt` run PMD, CPD, AppExchange, and Regex. Manual runs can select one engine or all engines. The PMD job runs aplint (upstream PMD rules) and PMD (restricted to the rules aplint implements) on the projects in [`scripts/corpus.txt`](../scripts/corpus.txt) and reports wall time (hyperfine), peak memory and per-rule agreement in the job summary. Run it locally with `scripts/compare.sh` (needs Java 17+, hyperfine and python3). A second job does the same for the flow rules against Code Analyzer's Flow Scanner, on the projects in [`scripts/flow-corpus.txt`](../scripts/flow-corpus.txt) and generated subflow projects; run it locally with `scripts/compare-flows.sh` (needs python3, npm and hyperfine). A third job measures [Regex rules](rules.md#regex-rules) on the Apex corpus and compares findings by rule, file, line and column.
- The `appexchange` job runs the bundled AppExchange Apex rules directly through PMD using JDK 21. It checks that both tools detect all 13 rules on fixtures, then measures the five Apex projects (only `force-app` for NPSP). Fixtures do not contribute to project agreement. Exact matches preserve duplicate counts and require the same rule, relative file and line. The `compare-appexchange` artifact includes sample times, Linux peak RSS, project revisions, excluded parse failures and unmatched locations. Differences are informational.

## Metadata validation

[Browse metadata benchmarks by release](https://mcarvin8.github.io/aplint/metadata/).
Stable releases publish the validated report. Pull requests and manual runs only upload artifacts.

The [Metadata benchmarks workflow](../.github/workflows/metadata-benchmark.yml) runs on
relevant pull requests, published releases and manual dispatch. It uses a release build on
Ubuntu and the five [pinned audit projects](metadata-audit.md#evidence-from-five-projects).
It fetches the exact revisions into temporary directories. It does not modify the projects'
dependency declarations or run project code.

Run from the repository root with Python 3.10+ and Git.

```sh
cargo build --locked --release
python3 scripts/benchmark_metadata.py target/release/aplint --runs 5
```

Use `--project NPSP` for one project. To use local Git sources instead of GitHub, pass
`--corpus path/to/parent` once or more. Each parent contains repositories named
`apex-recipes`, `NebulaLogger`, `NPSP`, `lwc-recipes` or `lwc-dreamhouse`. Only committed
data at the pinned revisions is used. Supply `--reference path/to/old/aplint` for a separate
comparison of default `--isolated` scans without metadata enabled. CI uses the published
v0.13.3 binary, the last release before the metadata rules.

### Reading the report

The four main scenarios select only [MD001 through MD010](rules.md#salesforce-metadata)
with all four inventories declared complete. Each sample launches a new CLI process.
The median includes startup, indexing, scanning and JSON serialization. It excludes
checkout, fixture edits and Python result validation. Each scenario has an untimed warmup.
The script does not flush the operating system's filesystem cache.

| Scenario | Timed work |
| --- | --- |
| Uncached | Full scan with a fresh project index and no CLI result cache |
| Cached | Unchanged full scan with a primed `--cache` |
| Manifest | Uncached scan restricted to one real LWC bundle with project-wide lookup |
| Rename | First cached full scan after renaming an imported Apex class outside the bundle |

The CLI reports files checked, which can include inputs requiring no parse. These counts
do not measure parser invocations. Metadata callers are rechecked on cached scans, so
cache hits on other inputs do not guarantee a speedup. Linux peak RSS comes from a separate
GNU time run. The summary shows the uncached peak. The `metadata-benchmarks` artifact
(`target/metadata-results.json` locally) includes individual samples, cache counts,
per-scenario peaks, revisions, changed caller counts and diagnostics for review.

### Correctness checks

The synthetic project must produce one finding per rule and none after repair. On each
real project the benchmark checks cached results against fresh diagnostics, requires MD006
in the selected bundle after the rename, then restores the class and checks the cache again.
Any findings on the untouched snapshots fail the job for review. A finding is a candidate
for investigation, not proof of a false positive. There is no external parity score or
timing threshold.

<a id="apex-cpd-comparison"></a>

## CPD comparison

Choose `cpd` in **Compare with External Tools** or change the CPD implementation,
tests or comparison scripts in a PR. Run locally with Python 3.10+, Git, Java 21
on PATH and an extracted PMD 7 distribution.

```bash
cargo build --release --locked
PMD_HOME=/path/to/pmd-bin-7.30.0 RUNS=5 python3 scripts/compare_cpd.py
```

Each timed comparison scans one language at a minimum of 100 tokens.
Before timing, each language must match a synthetic duplicate exactly.
The combined `--language all` scan must report one group for each language.
Older release binaries without `--language` run the Apex comparison only.

| Language | Projects |
| --- | --- |
| Apex | All five projects in [corpus.txt](../scripts/corpus.txt) |
| JavaScript and HTML | [lwc-recipes](https://github.com/trailheadapps/lwc-recipes) and NPSP |
| TypeScript | [code-analyzer-core](https://github.com/forcedotcom/code-analyzer-core), PMD engine sources |
| Visualforce | NPSP |
| XML | NebulaLogger and NPSP |

NPSP and lwc-recipes use `force-app`. The benchmark stages the same tracked files
for both tools. PMD discovers JavaScript as `ecmascript`. Staged copies of `.mjs`
and `.cjs` files receive a `.js` suffix and Aura `.cmp` files receive `.html`.
Reports use the original names. For the five additional languages, if PMD
reports lexical errors, the benchmark verifies the rejected paths against
the file inventory, records them in `skipped`, and reruns both tools on the
accepted files. Unexpected failures and empty corpora fail the comparison.

Set `CORPUS` to reuse project checkouts by the names above.
Use clean checkouts because the benchmark reads tracked files from disk.
Set `APLINT` to test another binary and `OUT` to change the output directory.

One untimed scan per tool collects findings and Linux peak RSS. The timed
runs alternate tool order and include startup, parsing and report generation
(aplint JSON and PMD XML). Speedup is mean PMD time divided by mean aplint time.

An exact group has the same token count and source ranges, including columns,
regardless of location order. Shared starts count unique relative paths and
start lines. This second measure can agree even when grouping or ranges differ.
Corpus differences are informational.

The `compare-cpd` artifact mirrors `target/compare-cpd-out/`. See `summary.md`
for the tables and `results.json` for revisions, samples, RSS and unmatched groups
and starts. The existing `projects` array and Pages headline remain Apex-only.
The `languages` object holds results for the five additional languages.
Group differences list the token count followed by locations in
`[path, start line, start column, end line, end column]` order.

## AppExchange comparison

To run the AppExchange comparison locally with Python 3.10+, npm and JDK 21:

```bash
cargo build --release --locked
npm install --prefix target/appexchange-ref --ignore-scripts @salesforce/code-analyzer-pmd-engine@0.48.0
ENGINE=target/appexchange-ref/node_modules/@salesforce/code-analyzer-pmd-engine python3 scripts/compare_appexchange.py
```

Set `RUNS` to change the five repetitions, `CORPUS` to reuse existing Git checkouts, or `OUT` to change the default `target/appexchange/out` directory.

## Comparing built-in Regex rules

To compare rule names and start locations with Code Analyzer locally, install Node.js and ripgrep, then run the following from the repository root. The reference engine is only used by this comparison.

```sh
cargo build
npm install --prefix target/regex-ref --ignore-scripts @salesforce/code-analyzer-regex-engine@0.41.0
node scripts/compare-regex.cjs path/to/project
```

For the full [benchmark corpus](../scripts/corpus.txt), run `cargo build --release` and `node scripts/benchmark-regex.cjs` with the same dependencies and Git. The script clones missing projects and writes `target/compare-regex-out/summary.md`, timing samples and findings. Set `RUNS` to change the five timed runs per tool (minimum two). Linux requires GNU time for peak memory.

Each measurement starts a fresh process and includes discovery and JSON output. The reference uses Node.js and ripgrep to run Salesforce's Regex engine directly. One warmup precedes the timed runs, which alternate tool order. Startup costs can dominate small projects. The comparison reports differences without imposing a performance threshold.

## Aura parity and performance

Run **Compare with External Tools** with `engine=aura`. The [comparison](../scripts/aura/compare.cjs)
enables all eight rules, including Lightning Locker. It uses Salesforce's Aura ESLint
plugin 3.0.0 directly because the [audited Code Analyzer inventory](lwc-audit.md)
doesn't include these rules.

Both CLIs scan the same eight fixtures and 56 NPSP controller, helper and renderer
scripts in isolation. The first run compares findings by file, rule, line, column,
severity and duplicate count. Differences fail the job. The next five runs alternate
tool order and measure elapsed time including startup, discovery and JSON output.
Startup can dominate small corpora. The `compare-aura` artifact includes normalized
findings, the NPSP revision and timing samples. CodSpeed measures in-memory linting
separately for the five default rules and all eight rules.

To reproduce with Node 24 and Git, run from the repository root.

```sh
cargo build --release --locked
npm ci --prefix scripts/aura --ignore-scripts
git clone https://github.com/SalesforceFoundation/NPSP.git target/aura-npsp
git -C target/aura-npsp checkout f5072b44781e7f31cb396c6919cfa7d0ead0ec6a
node scripts/aura/compare.cjs
```

## LWC TypeScript

Run **Compare with External Tools** with `engine=lwc-ts` for a release-mode build
of the selected branch. The Pages workflow runs the same comparison with the
published binary and typed fixtures from its release tag. The headline speedup
uses the combined upstream workspace. Earlier releases without these fixtures
skip this comparison. The [benchmark](../scripts/benchmark-lwc-ts.cjs) explicitly
enables all 48 Lightning rules with the TypeScript ESLint parser. Code Analyzer's
[default TypeScript configuration](lwc-audit.md#lwc-typescript-audit) omits these
rules. Neither CLI performs project type checking.

The benchmark measures the three typed rule fixtures separately from eight upstream
modules combined into one workspace. It copies only implementation files from the
[pinned checkouts](../.github/actions/benchmark-lwc-ts/action.yml). The Salesforce
playground uses `modules/x`, so the benchmark stages those bundles under `lwc/`.
No upstream build, dependency installation or project configuration is used.

| Upstream project | Modules | Matched findings |
| --- | ---: | ---: |
| [Gearset archive viewer](https://github.com/Gearset/archive-viewer-connector) | 2 | 5 |
| [Salesforce DX demo](https://github.com/wilkins88/lwc-ts) | 1 | 1 |
| [Salesforce LWC type integration playground](https://github.com/salesforce/lwc/tree/67161b881bc755825167e686e889b4bb35876463/packages/%40lwc/integration-types/src/playground/modules/x) | 5 | 2 |

One untimed run verifies discovery and compares file, rule, line, Unicode column,
severity and duplicates. Differences fail the job. Five timed runs per tool alternate
order and include process startup, discovery, linting and JSON output. These small
inputs primarily measure CLI latency. CodSpeed tracks in-memory performance separately
with `lwc/typescript`. The `compare-lwc-ts` artifact contains normalized findings,
project revisions, raw timing samples and a Markdown summary.

To reproduce from the repository root with Node 24 and Git, use the following commands.
Set `RUNS` to change the number of timed samples (minimum two).

```sh
cargo build --release --locked
npm ci --prefix scripts/lwc --ignore-scripts
git clone https://github.com/Gearset/archive-viewer-connector.git target/archive-viewer-connector
git -C target/archive-viewer-connector checkout 91c417471bbe3c06bb65f7866eb6d373640514ef
git clone https://github.com/wilkins88/lwc-ts.git target/lwc-ts
git -C target/lwc-ts checkout 4eeaeced6a4d43ca04603a9f7454c533234abef0
git clone --filter=blob:none --sparse https://github.com/salesforce/lwc.git target/lwc-upstream
git -C target/lwc-upstream sparse-checkout set packages/@lwc/integration-types/src/playground/modules/x
git -C target/lwc-upstream checkout 67161b881bc755825167e686e889b4bb35876463
node scripts/benchmark-lwc-ts.cjs
```

## LWC performance

Run **Compare with External Tools** with `engine=lwc` for both plugin parity and the
performance comparison. The [benchmark](../scripts/benchmark-lwc.cjs) runs the native
release CLI and Salesforce Code Analyzer's ESLint engine directly in separate fresh
processes. It includes discovery, initialization, linting and JSON output. It excludes
the Salesforce CLI, dependency installation and corpus preparation. Startup can
dominate these small projects.

Both tools scan copies of the same direct `lwc/<bundle>/*.js` files from LWC Recipes
and Dreamhouse, with no project configuration. The reference runs only the ESLint
aliases exported by the measured aplint binary. The harness checks file counts and
matches rule, file, line, Unicode column and duplicates before timing. The positive
fixtures are separate from the timed projects. When the binary includes LP005,
both tools receive a fixture-only policy marking `c/legacy` as deprecated. The
default deprecation list is empty. Each selected rule must produce a fixture finding.

Salesforce's recommended configuration flags `@api name_withUpper` under LW028,
while aplint uses the plugin default. The report counts this known difference.
Other differences fail the comparison.

Each tool gets one warmup followed by five timed runs in alternating order. The
project ratio divides the engine's mean time by aplint's mean time. The overall
speedup is the geometric mean of those ratios. Linux runs measure peak RSS separately
with GNU time. The artifact includes raw samples, revisions, selectors and findings.

To reproduce with Node.js 24, run these commands from the repository root. Use
`APLINT` to override the binary path and `RUNS` to change the sample count (minimum 2).

```sh
cargo build --release --locked
npm install --prefix target/lwc-engine --ignore-scripts --no-save @salesforce/code-analyzer-eslint-engine@0.48.0 @salesforce/code-analyzer-engine-api@0.43.0
git clone https://github.com/trailheadapps/lwc-recipes.git target/lwc-recipes
git -C target/lwc-recipes checkout --detach d8585027681f2889f154eb4e06b8071262ff682b
git clone https://github.com/trailheadapps/dreamhouse-lwc.git target/lwc-dreamhouse
git -C target/lwc-dreamhouse checkout --detach 3352f7cc61d3ad00ad1cd822822d11a07a9188bb
node scripts/benchmark-lwc.cjs
```

[Back to the documentation index](../README.md#documentation)
