#!/usr/bin/env bash
# Compare aplint with PMD on the projects in scripts/corpus.txt: speed
# (hyperfine, max RSS) and per-rule parity of findings. Writes
# $OUT/summary.md plus raw JSON for every run.
#
# Needs: a release build of aplint (cargo build --release), Java 17+,
# hyperfine, python3, git, curl, unzip. GNU time (/usr/bin/time) is optional
# and adds max RSS.
#
# Env: PMD_VERSION (default latest), RUNS (default 5), OUT, WORK, APLINT.
set -euo pipefail

ROOT=$(cd "$(dirname "$0")/.." && pwd)
APLINT=${APLINT:-$ROOT/target/release/aplint}
OUT=${OUT:-$ROOT/compare-out}
WORK=${WORK:-$ROOT/target/compare-work}
RUNS=${RUNS:-5}
PMD_VERSION=${PMD_VERSION:-latest}
mkdir -p "$OUT" "$WORK/corpus"

[ -x "$APLINT" ] || { echo "aplint not found at $APLINT; run cargo build --release" >&2; exit 1; }

# --- corpus -----------------------------------------------------------------
NAMES=()
: > "$OUT/corpus.tsv"
while read -r name repo; do
  [[ -z "$name" || "$name" == \#* ]] && continue
  dir="$WORK/corpus/$name"
  [ -d "$dir" ] || git clone --quiet --depth 1 "https://github.com/$repo.git" "$dir"
  printf '%s\t%s\t%s\n' "$name" "$repo" "$(git -C "$dir" rev-parse --short HEAD)" >> "$OUT/corpus.tsv"
  if [ "$repo" = SalesforceFoundation/NPSP ]; then
    python3 "$ROOT/scripts/configure_npsp.py" "$dir"
  fi
  NAMES+=("$name")
done < "$ROOT/scripts/corpus.txt"

# --- PMD --------------------------------------------------------------------
if [ "$PMD_VERSION" = latest ]; then
  auth=()
  [ -n "${GH_TOKEN:-}" ] && auth=(-H "Authorization: Bearer $GH_TOKEN")
  PMD_VERSION=$(curl -fsSL "${auth[@]}" https://api.github.com/repos/pmd/pmd/releases/latest \
    | python3 -c 'import json,sys; print(json.load(sys.stdin)["tag_name"].split("/")[-1])')
fi
PMD_HOME="$WORK/pmd-bin-$PMD_VERSION"
if [ ! -x "$PMD_HOME/bin/pmd" ]; then
  curl -fsSL -o "$WORK/pmd.zip" \
    "https://github.com/pmd/pmd/releases/download/pmd_releases%2F$PMD_VERSION/pmd-dist-$PMD_VERSION-bin.zip"
  unzip -q -o "$WORK/pmd.zip" -d "$WORK"
fi
PMD="$PMD_HOME/bin/pmd"
echo "$PMD_VERSION" > "$OUT/pmd-version.txt"
"$APLINT" --version > "$OUT/aplint-version.txt"

# PMD runs only the rules aplint implements, so the comparison is like for like.
RULESET="$OUT/ruleset.xml"
"$APLINT" rules --format pmd-ruleset > "$RULESET"
"$APLINT" rules --format json > "$OUT/rules.json"

# Pages also benchmarks older releases that reject unknown selectors.
IGNORE=flow
for category in regex appexchange lwc; do
  if grep -Eq "\"category\"[[:space:]]*:[[:space:]]*\"$category\"" "$OUT/rules.json"; then
    IGNORE="$IGNORE,$category"
  fi
done

pmd_cmd() { # dir report
  echo "$PMD check -d $1 -R $RULESET -f json -r $2 --no-cache --no-progress --no-fail-on-violation"
}
aplint_cmd() { # dir
  echo "$APLINT check $1 --format json --exit-zero --ignore $IGNORE"
}

have_gnu_time=false
/usr/bin/time -f %M true >/dev/null 2>&1 && have_gnu_time=true

for name in "${NAMES[@]}"; do
  dir="$WORK/corpus/$name"
  unset PMD_APEX_ROOT_DIRECTORY
  if [ -f "$dir/sfdx-project.json" ]; then
    export PMD_APEX_ROOT_DIRECTORY="$(cd "$dir" && pwd)"
  fi
  echo "== $name"
  # Findings (one untimed run each).
  $(aplint_cmd "$dir") > "$OUT/$name.aplint.json"
  $(pmd_cmd "$dir" "$OUT/$name.pmd.json") 2> "$OUT/$name.pmd.log" || true
  # PMD reports a bad ruleset as "[ERROR] ... Found no violations." and an
  # empty report; fail instead of publishing a comparison against nothing.
  if grep -q '^\[ERROR\]' "$OUT/$name.pmd.log"; then
    cat "$OUT/$name.pmd.log" >&2
    echo "PMD failed on $name; see above" >&2
    exit 1
  fi

  # Wall time. --shell=none runs each tool directly (no shell startup in the
  # timing); --output=null discards stdout without shell redirection.
  hyperfine --warmup 1 --runs "$RUNS" --ignore-failure --style basic \
    --shell=none --output=null \
    --export-json "$OUT/$name.hyperfine.json" \
    -n aplint "$(aplint_cmd "$dir")" \
    -n pmd "$(pmd_cmd "$dir" /dev/null)"

  # Peak memory.
  if $have_gnu_time; then
    /usr/bin/time -f %M -o "$OUT/$name.aplint.rss" $(aplint_cmd "$dir") > /dev/null
    /usr/bin/time -f %M -o "$OUT/$name.pmd.rss" $(pmd_cmd "$dir" /dev/null) 2>/dev/null || true
  fi
done

python3 "$ROOT/scripts/parity.py" "$OUT" "$WORK/corpus" "${NAMES[@]}" > "$OUT/summary.md"
cat "$OUT/summary.md"
