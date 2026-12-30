"""Compare fresh aplint and PMD Apex CPD processes on the same staged files."""
import json
import os
import shutil
import statistics
import subprocess
import sys
import tempfile
import time
import xml.etree.ElementTree as ET
from collections import Counter
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
MINIMUM = 100


def run(*args):
    return subprocess.check_output(args, text=True).strip()


def groups(data, root, reference):
    def location(site, fields):
        path = Path(site["path"]).relative_to(root).as_posix()
        return (path, *(int(site[key]) for key in fields))

    if reference:
        xml = ET.fromstring(data)
        if xml.tag.split("}")[-1] != "pmd-cpd" or xml.findall(".//{*}error"):
            raise ValueError("Invalid PMD report or processing errors")
        fields = ("line", "column", "endline", "endcolumn")
        rows = ((int(g.attrib["tokens"]), [s.attrib for s in g.findall("{*}file")])
                for g in xml.findall("{*}duplication"))
    else:
        fields = ("start_line", "start_column", "end_line", "end_column")
        rows = ((g["tokens"], g["locations"]) for g in json.loads(data))
    result = Counter()
    for tokens, sites in rows:
        if tokens < MINIMUM or len(sites) < 2:
            raise ValueError("Invalid CPD group")
        result[tokens, tuple(sorted(location(s, fields) for s in sites))] += 1
    return result


def parity(a, p):
    def starts(counts):
        return {site[:2] for _, sites in counts for site in sites}

    def compare(left, right):
        return dict(aplint=left.total(), pmd=right.total(), matched=(left & right).total(),
                    onlyAplint=sorted((left - right).elements()),
                    onlyPMD=sorted((right - left).elements()))

    return dict(groups=compare(a, p), starts=compare(Counter(starts(a)), Counter(starts(p))))


def measure(name, path, aplint, java, out, runs):
    args = ["--minimum-tokens", str(MINIMUM)]
    commands = {
        "aplint": [aplint, "cpd", "--isolated", "--exit-zero", "--format", "json", *args, path],
        "pmd": [*java, "cpd", "--language", "apex", "--no-fail-on-violation",
                "--format", "xml", *args, "--dir", path],
    }
    reports, rss = {}, {}
    for tool, cmd in commands.items():
        # The untimed parity scan warms file caches and measures peak memory.
        meter = out / f"{name}.{tool}.rss"
        if sys.platform == "linux" and Path("/usr/bin/time").exists():
            cmd = ["/usr/bin/time", "-f", "%M", "-o", meter, *cmd]
        raw = subprocess.check_output(cmd)
        if cmd[0] == "/usr/bin/time":
            rss[tool] = int(meter.read_text()) / 1024
        reports[tool] = groups(raw, path, tool == "pmd")
        if tool == "pmd":
            xml = ET.fromstring(raw)
            scanned = {Path(f.attrib["path"]) for f in xml.findall("{*}file")}
            if scanned != {p for p in path.rglob("*") if p.is_file()}:
                raise ValueError(f"{name}: PMD did not scan the staged corpus")
            version = xml.attrib["pmdVersion"]

    samples = {tool: [] for tool in commands}
    for i in range(runs):
        for tool in list(commands)[::1 if i % 2 == 0 else -1]:
            start = time.perf_counter()
            subprocess.run(commands[tool], stdout=subprocess.DEVNULL, check=True)
            samples[tool].append(time.perf_counter() - start)
    return dict(project=name, files=len(scanned), pmdVersion=version, seconds=samples,
                peakMiB=rss, **parity(reports["aplint"], reports["pmd"]))


def stage(checkout, dest, name):
    paths = run("git", "-C", checkout, "ls-files", "-z", "--",
                "force-app" if name == "NPSP" else ".").split("\0")
    for rel in paths:
        if Path(rel).suffix.lower() not in {".cls", ".trigger"}:
            continue
        source = checkout / rel
        if not source.resolve().is_relative_to(checkout):
            raise ValueError(f"Source outside checkout: {rel}")
        target = dest / rel
        target.parent.mkdir(parents=True, exist_ok=True)
        shutil.copyfile(source, target)
    if not dest.exists():
        raise ValueError(f"No Apex files found for {name}")


def summary(report):
    rows = report["projects"]
    lines = ["## Apex duplicate detection", "",
             f"{report['aplint']} vs PMD {rows[0]['pmdVersion']} at {MINIMUM} tokens.",
             f"Mean of {report['runs']} fresh CLI runs after one warmup, including JVM startup "
             "and report generation. Peak RSS measured separately in MiB.", "",
             "| Project | Files | aplint (s) | PMD (s) | Speedup | aplint RSS | PMD RSS |",
             "|---|---:|---:|---:|---:|---:|---:|"]
    for row in rows:
        a, p = (statistics.mean(row["seconds"][t]) for t in ("aplint", "pmd"))
        memory = " | ".join(f"{row['peakMiB'][t]:.1f}" if t in row["peakMiB"] else "-"
                            for t in ("aplint", "pmd"))
        lines.append(f"| {row['project']} | {row['files']} | {a:.4f} | {p:.4f} | "
                     f"{p/a:.2f}x | {memory} |")
    lines += ["", "Exact groups require equal token counts and all relative file ranges. "
              "Starts count distinct (file, start line) pairs regardless of grouping.", "",
              "| Project | aplint groups | PMD groups | Exact | aplint starts | PMD starts | Shared |",
              "|---|---:|---:|---:|---:|---:|---:|"]
    for row in rows:
        counts = [str(row[k][t]) for k in ("groups", "starts") for t in ("aplint", "pmd", "matched")]
        lines.append(f"| {row['project']} | " + " | ".join(counts) + " |")
    return "\n".join(lines) + "\n"


def main():
    runs = int(os.environ.get("RUNS", "5"))
    if runs < 2:
        raise ValueError("RUNS must be at least 2")
    corpus = Path(os.environ.get("CORPUS", ROOT / "target/cpd-corpus")).resolve()
    out = Path(os.environ.get("OUT", ROOT / "target/compare-cpd-out")).resolve()
    out.mkdir(parents=True, exist_ok=True)
    aplint = Path(os.environ.get("APLINT", ROOT / "target/release/aplint")).resolve()
    java = ["java", "-cp", str(Path(os.environ["PMD_HOME"]).resolve() / "lib/*"),
            "net.sourceforge.pmd.cli.PmdCli"]
    report = dict(aplint=run(aplint, "--version"), runs=runs, minimumTokens=MINIMUM, projects=[])
    with tempfile.TemporaryDirectory() as tmp:
        fixture = Path(tmp) / "fixture"
        fixture.mkdir()
        body = "".join(f"Integer v{i} = {i};\n" for i in range(20))
        for cls in ("First", "Second"):
            (fixture / f"{cls}.cls").write_text(f"class {cls} {{\n{body}}}\n")
        check = measure("fixture", fixture, aplint, java, out, 0)
        if any(check["groups"][key] != 1 for key in ("aplint", "pmd", "matched")):
            raise ValueError(f"Fixture mismatch: {check}")
        for line in (ROOT / "scripts/corpus.txt").read_text().splitlines():
            if not line.strip() or line.startswith("#"):
                continue
            name, repo = line.split()
            print(f"Checking {name}", flush=True)
            checkout = corpus / name
            if not checkout.exists():
                subprocess.run(["git", "clone", "--depth", "1",
                                f"https://github.com/{repo}.git", checkout], check=True)
            path = Path(tmp) / name
            stage(checkout, path, name)
            row = measure(name, path, aplint, java, out, runs)
            row.update(repo=repo, sha=run("git", "-C", checkout, "rev-parse", "HEAD"))
            report["projects"].append(row)
    (out / "results.json").write_text(json.dumps(report, indent=2) + "\n")
    markdown = summary(report)
    (out / "summary.md").write_text(markdown, encoding="utf-8")
    print(markdown)


if __name__ == "__main__":
    main()
