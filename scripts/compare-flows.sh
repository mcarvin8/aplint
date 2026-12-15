#!/usr/bin/env bash
# Compare aplint's flow rules with Salesforce Code Analyzer's Flow Scanner on
# the projects in scripts/flow-corpus.txt, plus generated projects with
# cycles of subflow calls: speed (hyperfine, max RSS) and per-rule parity of
# findings. Writes $OUT/summary.md plus raw JSON for every run.
#
# Flow Scanner is the Python program inside the
# @salesforce/code-analyzer-flow-engine npm package; it is run the way Code
# Analyzer runs it (`python -m flow_scanner` from its folder), without the
# `sf` CLI around it.
#
# Needs: a release build of aplint (cargo build --release), python3 (3.10+),
# npm, hyperfine, git. GNU time (/usr/bin/time) is optional and adds max RSS.
#
# Env: ENGINE_VERSION (default in this file), RUNS (default 5), OUT, WORK,
# APLINT, PYTHON (default python3), CORPUS (default scripts/flow-corpus.txt).
set -euo pipefail

ROOT=$(cd "$(dirname "$0")/.." && pwd)
APLINT=${APLINT:-$ROOT/target/release/aplint}
OUT=${OUT:-$ROOT/compare-flows-out}
WORK=${WORK:-$ROOT/target/compare-flows-work}
RUNS=${RUNS:-5}
PYTHON=${PYTHON:-python3}
CORPUS=${CORPUS:-$ROOT/scripts/flow-corpus.txt}
# Pinned: a new engine can change findings; bump it on purpose.
ENGINE_VERSION=${ENGINE_VERSION:-0.42.0}
mkdir -p "$OUT" "$WORK/corpus"
OUT=$(cd "$OUT" && pwd)
WORK=$(cd "$WORK" && pwd)

[ -x "$APLINT" ] || { echo "aplint not found at $APLINT; run cargo build --release" >&2; exit 1; }

# --- corpus -----------------------------------------------------------------
NAMES=()
: > "$OUT/corpus.tsv"
while read -r name repo; do
  [[ -z "$name" || "$name" == \#* ]] && continue
  dir="$WORK/corpus/$name"
  [ -d "$dir" ] || git clone --quiet --depth 1 "https://github.com/$repo.git" "$dir"
  printf '%s\t%s\t%s\n' "$name" "$repo" "$(git -C "$dir" rev-parse --short HEAD)" >> "$OUT/corpus.tsv"
  NAMES+=("$name")
done < "$CORPUS"

# Real projects rarely call subflows in a cycle, so CyclicSubflow is checked
# on generated ones.
rm -rf "$WORK/corpus/subflow-cycles"
"$PYTHON" -I "$ROOT/scripts/gen_subflow_cycles.py" "$WORK/corpus/subflow-cycles"
# A repository of its own, so no enclosing .gitignore hides it from aplint.
git -C "$WORK/corpus/subflow-cycles" init --quiet
git -C "$WORK/corpus/subflow-cycles" add --all
printf '%s\t%s\t%s\n' subflow-cycles "(generated)" - >> "$OUT/corpus.tsv"
NAMES+=(subflow-cycles)

# --- Flow Scanner -----------------------------------------------------------
ENGINE="$WORK/engine-$ENGINE_VERSION"
if [ ! -d "$ENGINE/package/FlowScanner" ]; then
  mkdir -p "$ENGINE"
  (cd "$ENGINE" && npm pack --silent "@salesforce/code-analyzer-flow-engine@$ENGINE_VERSION" > pack.txt \
    && tar -xzf "$(tail -n 1 pack.txt)")
fi
FS_ROOT="$ENGINE/package/FlowScanner"
echo "$ENGINE_VERSION" > "$OUT/engine-version.txt"
"$APLINT" --version > "$OUT/aplint-version.txt"
"$PYTHON" --version > "$OUT/python-version.txt"
"$APLINT" rules --format json > "$OUT/rules.json"

# Code Analyzer's Flow Scanner rules, all of which aplint has a code for.
QUERIES=$("$PYTHON" -c '
import json, sys
names = [r["name"] for r in json.load(open(sys.argv[1])) if r["code"].startswith("AL7")]
print(",".join(names))' "$OUT/rules.json")

have_gnu_time=false
/usr/bin/time -f %M true >/dev/null 2>&1 && have_gnu_time=true

# Flow Scanner runs from its own folder, with it on the path; aplint ignores both.
cd "$FS_ROOT"
export PYTHONPATH="$FS_ROOT"

for name in "${NAMES[@]}"; do
  dir="$WORK/corpus/$name"
  echo "== $name"
  # The flows both tools check: tracked files minus gitignored ones (some
  # repos commit flows under ignored folders, which aplint skips).
  git -C "$dir" ls-files -c -i --exclude-standard -- '*.flow-meta.xml' '*.flow' > "$WORK/$name.ignored"
  git -C "$dir" ls-files -c -- '*.flow-meta.xml' '*.flow' \
    | { grep -vxF -f "$WORK/$name.ignored" || true; } \
    | sed "s|^|$dir/|" > "$OUT/$name.flows.txt"
  # Windows Python (Git Bash) needs C:/ paths.
  if command -v cygpath > /dev/null; then
    cygpath -m -f "$OUT/$name.flows.txt" > "$OUT/$name.flows.tmp" && mv "$OUT/$name.flows.tmp" "$OUT/$name.flows.txt"
  fi
  wc -l < "$OUT/$name.flows.txt" > "$OUT/$name.count"

  fs_cmd() { # json-report
    echo "$PYTHON -m flow_scanner --no_log --workspace $OUT/$name.flows.txt --target $OUT/$name.flows.txt --queries $QUERIES --json $1"
  }
  aplint_cmd() {
    echo "$APLINT check $dir --select flow --format json --exit-zero"
  }

  # Findings (one untimed run each). Flow Scanner refuses to overwrite a report.
  rm -f "$OUT/$name.fs.json"
  $(fs_cmd "$OUT/$name.fs.json") > "$OUT/$name.fs.log" 2>&1 || true
  if [ ! -s "$OUT/$name.fs.json" ]; then
    tail -n 50 "$OUT/$name.fs.log" >&2
    echo "Flow Scanner failed on $name; see above" >&2
    exit 1
  fi
  $(aplint_cmd) > "$OUT/$name.aplint.json"

  # Wall time. --shell=none runs each tool directly; the prepare step deletes
  # the report Flow Scanner won't overwrite.
  report="$WORK/$name.timed.json"
  hyperfine --warmup 1 --runs "$RUNS" --ignore-failure --style basic \
    --shell=none --output=null \
    --export-json "$OUT/$name.hyperfine.json" \
    -n aplint "$(aplint_cmd)" \
    --prepare "rm -f $report" -n flow-scanner "$(fs_cmd "$report")"

  # Peak memory.
  if $have_gnu_time; then
    /usr/bin/time -f %M -o "$OUT/$name.aplint.rss" $(aplint_cmd) > /dev/null
    rm -f "$report"
    /usr/bin/time -f %M -o "$OUT/$name.fs.rss" $(fs_cmd "$report") > /dev/null 2>&1 || true
  fi
done

"$PYTHON" -I "$ROOT/scripts/flow_parity.py" "$OUT" "${NAMES[@]}" > "$OUT/summary.md"
cat "$OUT/summary.md"
