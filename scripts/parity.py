#!/usr/bin/env python3
"""Summarise a scripts/compare.sh run as Markdown.

usage: parity.py OUT_DIR CORPUS_DIR NAME...

Findings are matched on (file, rule, line). Findings of the same rule in the
same file that are at most NEAR lines apart also count as matched ("near"),
because the two tools sometimes anchor a finding on different lines of the
same construct (an annotation vs. the method name, for example).
"""
import collections
import json
import os
import sys

NEAR = 3


def load(path, default=None):
    try:
        with open(path, encoding="utf-8") as f:
            return json.load(f)
    except (OSError, ValueError):
        return default


def norm(path, root):
    return os.path.relpath(os.path.realpath(path), os.path.realpath(root)).replace("\\", "/")


def aplint_findings(out, name, root):
    return [(norm(d["path"], root), d["rule"], d["line"]) for d in load(f"{out}/{name}.aplint.json", [])]


def pmd_findings(out, name, root):
    data = load(f"{out}/{name}.pmd.json", {}) or {}
    found = []
    for f in data.get("files", []):
        for v in f.get("violations", []):
            found.append((norm(f["filename"], root), v["rule"], v["beginline"]))
    errors = data.get("processingErrors", [])
    # Files PMD could not parse have no PMD findings at all; leave them out of
    # the comparison (an error in one rule only affects that rule).
    unparsed = {norm(e["filename"], root) for e in errors if "ParseException" in e.get("message", "")}
    return found, len(errors), unparsed


def match(pmd, apl):
    """Returns (exact, near, only_pmd, only_aplint) Counters keyed by rule."""
    exact, near = collections.Counter(), collections.Counter()
    left_p = collections.Counter(pmd)
    left_a = collections.Counter(apl)
    for k in list(left_p):
        n = min(left_p[k], left_a.get(k, 0))
        if n:
            exact[k[1]] += n
            left_p[k] -= n
            left_a[k] -= n
    by_file_rule = collections.defaultdict(list)
    for (f, r, line), n in left_a.items():
        by_file_rule[(f, r)].extend([line] * n)
    for (f, r, line), n in list(left_p.items()):
        for _ in range(n):
            cands = by_file_rule.get((f, r), [])
            best = min(cands, key=lambda x: abs(x - line), default=None)
            if best is not None and abs(best - line) <= NEAR:
                cands.remove(best)
                near[r] += 1
                left_p[(f, r, line)] -= 1
                left_a[(f, r, best)] -= 1
    only_p = collections.Counter()
    only_a = collections.Counter()
    for (_, r, _), n in left_p.items():
        only_p[r] += n
    for (_, r, _), n in left_a.items():
        only_a[r] += n
    return exact, near, only_p, only_a


def count_files(root):
    return sum(
        1
        for _, _, files in os.walk(root)
        for f in files
        if f.endswith((".cls", ".trigger"))
    )


def timing(result):
    """(mean, stddev) wall time in seconds from a hyperfine result, for both
    the 1.x export (`mean`, `stddev`) and the 2.x one (`measurements`)."""
    if "mean" in result:
        return result["mean"], result.get("stddev") or 0.0
    values = [
        m["time_wall_clock"]["value"]
        for m in result.get("measurements", [])
        if "time_wall_clock" in m
    ]
    if not values:
        return None
    mean = sum(values) / len(values)
    var = sum((v - mean) ** 2 for v in values) / (len(values) - 1) if len(values) > 1 else 0.0
    return mean, var**0.5


def read_text(path):
    try:
        with open(path, encoding="utf-8") as f:
            return f.read().strip()
    except OSError:
        return None


def main():
    out, corpus_dir, names = sys.argv[1], sys.argv[2], sys.argv[3:]
    # Apex rules only: flow rules have no PMD counterpart.
    rules = {r["name"]: r["code"] for r in load(f"{out}/rules.json", []) if r.get("pmd")}
    shas = {}
    for line in open(f"{out}/corpus.tsv", encoding="utf-8"):
        n, repo, sha = line.rstrip("\n").split("\t")
        shas[n] = (repo, sha)

    print("## aplint vs PMD\n")
    print(f"{read_text(f'{out}/aplint-version.txt')} vs PMD {read_text(f'{out}/pmd-version.txt')}, "
          f"PMD limited to the {len(rules)} rules aplint implements.\n")

    if any(repo == "SalesforceFoundation/NPSP" for repo, _ in shas.values()):
        print("Both tools use the same NPSP checkout with `npe01`, `npo02`, `npe03`, `npe4` and "
              "`npe5` declared in `plugins.dependencies`.\n")

    print("### Speed\n")
    print("| Project | Files | aplint | PMD | Speedup | aplint max RSS | PMD max RSS |")
    print("|---|---:|---:|---:|---:|---:|---:|")
    totals = collections.defaultdict(lambda: [0, 0, 0, collections.Counter(), collections.Counter()])
    pmd_errors = 0
    for name in names:
        root = f"{corpus_dir}/{name}"
        hf = load(f"{out}/{name}.hyperfine.json", {"results": []})
        t = {r.get("name") or r["command"]: timing(r) for r in hf["results"]}

        def fmt(r):
            return f"{r[0]:.2f} s ± {r[1]:.2f}" if r else "n/a"

        a, p = t.get("aplint"), t.get("pmd")
        speedup = f"{p[0] / a[0]:.0f}×" if a and p and a[0] else "n/a"

        def rss(tool):
            # GNU time may write "Command exited with non-zero status N" first.
            v = (read_text(f"{out}/{name}.{tool}.rss") or "").splitlines()
            v = v[-1].strip() if v else ""
            return f"{int(v) / 1024:.0f} MiB" if v.isdigit() else "n/a"

        repo, sha = shas.get(name, (name, "?"))
        print(f"| [{name}](https://github.com/{repo}/tree/{sha}) | {count_files(root)} | {fmt(a)} | {fmt(p)} "
              f"| {speedup} | {rss('aplint')} | {rss('pmd')} |")

        pmd, errors, unparsed = pmd_findings(out, name, root)
        pmd_errors += errors
        apl = [x for x in aplint_findings(out, name, root) if x[0] not in unparsed]
        exact, near, only_p, only_a = match(pmd, apl)
        for r in set(exact) | set(near) | set(only_p) | set(only_a):
            tt = totals[r]
            tt[0] += exact[r]
            tt[1] += near[r]
            tt[3][name] += only_p[r]
            tt[4][name] += only_a[r]

    print("\n### Parity per rule (all projects)\n")
    print("Matched = same file, rule and line (or within "
          f"{NEAR} lines). Agreement = matched / (matched + only PMD + only aplint).\n")
    print("| Code | Rule | Matched | (of which near) | Only PMD | Only aplint | Agreement |")
    print("|---|---|---:|---:|---:|---:|---:|")
    for r in sorted(set(totals) | set(rules), key=lambda r: rules.get(r, "ZZ" + r)):
        exact, near, _, op, oa = totals[r] if r in totals else (0, 0, 0, collections.Counter(), collections.Counter())
        m = exact + near
        p, a = sum(op.values()), sum(oa.values())
        denom = m + p + a
        agree = f"{100 * m / denom:.0f}%" if denom else "–"
        print(f"| {rules.get(r, '—')} | {r} | {m} | {near} | {p} | {a} | {agree} |")
    if pmd_errors:
        print(f"\nPMD reported {pmd_errors} processing error(s); aplint findings in files PMD "
              "could not parse are left out of the parity table.")


if __name__ == "__main__":
    main()
