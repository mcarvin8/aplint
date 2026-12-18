"""Compare the AppExchange Apex rules directly with Salesforce's bundled PMD."""
import json
import os
import shutil
import statistics
import subprocess
import sys
import tempfile
import time
from collections import Counter
from pathlib import Path

from parity import norm

ROOT = Path(__file__).resolve().parents[1]


def run(*args):
    return subprocess.check_output(args, text=True).strip()


def findings(report, root, reference):
    if not reference:
        return Counter((d["rule"], norm(d["path"], root), d["line"]) for d in report)
    if report["configurationErrors"]:
        raise ValueError(report["configurationErrors"])
    return Counter((v["rule"], norm(f["filename"], root), v["beginline"])
                   for f in report["files"] for v in f["violations"])


def scan(name, root, commands, out):
    reports = {}
    memory = {}
    for tool, cmd in commands.items():
        if sys.platform == "linux" and Path("/usr/bin/time").exists():
            rss = out / f"{name}.{tool}.rss"
            cmd = ["/usr/bin/time", "-f", "%M", "-o", str(rss), *cmd]
        with (out / f"{name}.{tool}.json").open("wb") as stream:
            subprocess.run(cmd, stdout=stream, check=True)
        if cmd[0] == "/usr/bin/time":
            memory[tool] = int(rss.read_text().strip()) / 1024
        reports[tool] = json.loads((out / f"{name}.{tool}.json").read_bytes())
    errors = reports["pmd"]["processingErrors"]
    if any("ParseException" not in e["message"] for e in errors):
        raise ValueError(errors)
    skipped = {norm(e["filename"], root) for e in errors}
    counts = {}
    for tool, data in reports.items():
        keys = findings(data, root, tool == "pmd")
        counts[tool] = Counter({k: n for k, n in keys.items() if k[1] not in skipped})
    return counts, sorted(skipped), memory, reports["pmd"]["pmdVersion"]


def timings(commands, runs):
    samples = {tool: [] for tool in commands}
    for i in range(runs):
        for tool in list(commands)[::1 if i % 2 == 0 else -1]:
            start = time.perf_counter()
            subprocess.run(commands[tool], stdout=subprocess.DEVNULL, check=True)
            samples[tool].append(time.perf_counter() - start)
    return samples


def by_rule(counts):
    totals = Counter()
    for (rule, _, _), count in counts.items():
        totals[rule] += count
    return totals


def compare(name, path, aplint, java, out, rules):
    print(f"Checking {name}", flush=True)
    commands = {
        "aplint": [aplint, "check", "--isolated", "--select", "appexchange",
                   "--format", "json", "--exit-zero", str(path)],
        "pmd": [*java, str(path)],
    }
    counts, skipped, memory, version = scan(name, path, commands, out)
    a, p = counts["aplint"], counts["pmd"]
    unknown = (by_rule(a).keys() | by_rule(p).keys()) - rules.keys()
    if unknown:
        raise ValueError(f"Unexpected rules: {unknown}")
    diffs = {"onlyAplint": a - p, "onlyPMD": p - a}
    row = dict(project=name, pmdVersion=version, skipped=skipped, peakMiB=memory,
               matched=by_rule(a & p), **{k: by_rule(v) for k, v in diffs.items()})
    row["differences"] = {k: [dict(rule=r, file=f, line=l, count=n)
                              for (r, f, l), n in sorted(v.items())] for k, v in diffs.items()}
    return row, commands


def summary(report, rules):
    rows = report["projects"]
    lines = ["## AppExchange Apex comparison", "",
             f"{report['aplint']} vs Salesforce PMD engine {report['engine']} "
             f"(PMD {report['fixtures']['pmdVersion']}).",
             f"Both tools detected all {len(rules)} rules on fixtures. Fixtures are excluded below.",
             "", f"Mean seconds over {report['runs']} fresh processes after one warmup. "
             "Includes JSON output and JVM startup. Peak RSS is measured separately in MiB.", "",
             "| Project | aplint | PMD | Speedup | aplint RSS | PMD RSS | Parse exclusions |",
             "|---|---:|---:|---:|---:|---:|---:|"]
    for row in rows:
        a, p = (statistics.mean(row["seconds"][tool]) for tool in ("aplint", "pmd"))
        rss = [f"{v:.0f}" if v else "n/a" for v in
               (row["peakMiB"].get(tool) for tool in ("aplint", "pmd"))]
        lines.append(f"| [{row['project']}](https://github.com/{row['repo']}/tree/{row['sha']}) "
                     f"| {a:.3f} | {p:.3f} | {p/a:.1f}x | {rss[0]} | {rss[1]} | {len(row['skipped'])} |")
    lines += ["", "Exact matches require the same rule, relative file and line, including repeats. "
              "Files PMD cannot parse are excluded on both sides. See results.json for locations.", "",
              "| Code | Rule | Matched | Only PMD | Only aplint | Agreement |", "|---|---|---:|---:|---:|---:|"]
    for rule, code in sorted(rules.items(), key=lambda pair: pair[1]):
        m, p, a = (sum(row[k][rule] for row in rows) for k in ("matched", "onlyPMD", "onlyAplint"))
        ratio = f"{m/(m+p+a):.1%}" if m+p+a else "n/a"
        lines.append(f"| {code} | {rule} | {m} | {p} | {a} | {ratio} |")
    matched, only_p, only_a = (sum(sum(row[key].values()) for row in rows)
                               for key in ("matched", "onlyPMD", "onlyAplint"))
    total = matched + only_p + only_a
    agreement = f"{matched / total:.1%}" if total else "n/a"
    lines.append(f"| | **Total** | {matched} | {only_p} | {only_a} | {agreement} |")
    return "\n".join(lines) + "\n"


def main():
    work = Path(os.environ.get("WORK", ROOT / "target/appexchange")).resolve()
    out = Path(os.environ.get("OUT", work / "out")).resolve()
    work.mkdir(parents=True, exist_ok=True)
    out.mkdir(parents=True, exist_ok=True)
    corpus = Path(os.environ.get("CORPUS", work / "corpus")).resolve()
    engine = Path(os.environ["ENGINE"]).resolve()
    libs = str(engine / "dist/java-lib/*")
    aplint = str(Path(os.environ.get("APLINT", ROOT / ("target/release/aplint.exe" if os.name == "nt" else "target/release/aplint"))).resolve())
    runs = int(os.environ.get("RUNS", "5"))
    if runs < 2:
        raise ValueError("RUNS must be at least 2")
    subprocess.run(["javac", "-proc:none", "-cp", libs, "-d", work,
                    ROOT / "scripts/AppExchange.java"], check=True)
    java = ["java", "-cp", os.pathsep.join([str(work), libs]), "AppExchange"]
    rules = {r["name"]: r["code"] for r in json.loads(run(aplint, "rules", "--format", "json"))
             if r["category"] == "appexchange"}
    if not rules:
        raise ValueError("No AppExchange rules registered")
    with tempfile.TemporaryDirectory() as tmp:
        for path in (ROOT / "tests/fixtures/rules").glob("AL0*"):
            shutil.copyfile(path, Path(tmp) / path.name)
        fixtures, _ = compare("fixtures", Path(tmp), aplint, java, out, rules)
        missing = rules.keys() - fixtures["matched"].keys()
        if missing or fixtures["skipped"]:
            raise ValueError(f"Fixture coverage failed: {missing}, {fixtures['skipped']}")
    report = dict(aplint=run(aplint, "--version"), runs=runs, fixtures=fixtures, projects=[],
                  engine=json.loads((engine / "package.json").read_bytes())["version"])
    for line in (ROOT / "scripts/corpus.txt").read_text().splitlines():
        if not line.strip() or line.startswith("#"):
            continue
        name, repo = line.split()
        checkout = corpus / name
        if not checkout.exists():
            subprocess.run(["git", "clone", "--quiet", "--depth", "1",
                            f"https://github.com/{repo}.git", checkout], check=True)
        path = checkout / "force-app" if name == "NPSP" else checkout
        row, commands = compare(name, path, aplint, java, out, rules)
        row.update(repo=repo, sha=run("git", "-C", checkout, "rev-parse", "HEAD"),
                   seconds=timings(commands, runs))
        report["projects"].append(row)
    (out / "results.json").write_text(json.dumps(report, indent=2) + "\n")
    markdown = summary(report, rules)
    (out / "summary.md").write_text(markdown, encoding="utf-8")
    print(markdown)


if __name__ == "__main__":
    main()
