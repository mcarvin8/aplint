"""Compare fresh aplint and PMD CPD processes on the same staged files."""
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
# The first extension is used for the smoke fixture.
SUFFIXES = {
    "apex": (".cls", ".trigger"),
    "javascript": (".js", ".mjs", ".cjs"),
    "typescript": (".ts",),
    "html": (".html", ".htm", ".xhtml", ".xht", ".shtml", ".cmp"),
    "visualforce": (".page", ".component"),
    "xml": (".xml",),
}
# PMD discovers files by extension even with an explicit language.
ALIASES = {".mjs": ".js", ".cjs": ".js", ".cmp": ".html"}
EXTRA_REPOS = {
    "lwc-recipes": "trailheadapps/lwc-recipes",
    "code-analyzer-core": "forcedotcom/code-analyzer-core",
}
SCOPES = {
    "lwc-recipes": "force-app",
    "NPSP": "force-app",
    "code-analyzer-core": "packages/code-analyzer-pmd-engine/src",
}
PROJECTS = {
    "javascript": ["lwc-recipes", "NPSP"],
    "typescript": ["code-analyzer-core"],
    "html": ["lwc-recipes", "NPSP"],
    "visualforce": ["NPSP"],
    "xml": ["NebulaLogger", "NPSP"],
}


def run(*args):
    return subprocess.check_output(args, text=True).strip()


def groups(data, root, reference, aliases=None):
    def location(site, fields):
        path = Path(site["path"]).relative_to(root).as_posix()
        return ((aliases or {}).get(path, path), *(int(site[key]) for key in fields))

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


def rejected_files(raw, files):
    """Only skip named PMD lexer failures in the staged directory."""
    xml = ET.fromstring(raw)
    errors = xml.findall("{*}error")
    if not errors or any(not e.attrib["msg"].startswith("LexException:") for e in errors):
        raise ValueError("Unexpected PMD processing failure")
    rejected = {Path(e.attrib["filename"]) for e in errors}
    accepted = {Path(f.attrib["path"]) for f in xml.findall("{*}file")}
    if not rejected < files or not accepted or accepted != files - rejected:
        raise ValueError("PMD file inventory does not explain the lexical errors")
    return rejected


def measure(name, path, aplint, java, out, runs, language, aliases):
    args = ["--minimum-tokens", str(MINIMUM)]
    selector = [] if language == "apex" else ["--language", language]
    reference = "ecmascript" if language == "javascript" else language
    commands = {
        "pmd": [*java, "cpd", "--language", reference, "--no-fail-on-violation",
                "--format", "xml", *args, "--dir", path],
        "aplint": [aplint, "cpd", *selector, "--isolated", "--exit-zero",
                   "--format", "json", *args, path],
    }
    reports, rss, skipped = {}, {}, []
    files = {p for p in path.rglob("*") if p.is_file()}
    for tool, cmd in commands.items():
        # The untimed parity scan warms file caches and measures peak memory.
        meter = out / f"{language}.{name}.{tool}.rss"
        if sys.platform == "linux" and Path("/usr/bin/time").exists():
            cmd = ["/usr/bin/time", "-f", "%M", "-o", meter, *cmd]
        scan = subprocess.run(cmd, stdout=subprocess.PIPE)
        if tool == "pmd" and runs and language != "apex" and scan.returncode == 5:
            rejected = rejected_files(scan.stdout, files)
            for file in sorted(rejected):
                rel = file.relative_to(path).as_posix()
                skipped.append(aliases.get(rel, rel))
                file.unlink()  # Private copies made by stage(), never the checkout.
            files -= rejected
            scan = subprocess.run(cmd, stdout=subprocess.PIPE)
        scan.check_returncode()
        if cmd[0] == "/usr/bin/time":
            rss[tool] = int(meter.read_text().strip()) / 1024
        reports[tool] = groups(scan.stdout, path, tool == "pmd", aliases)
        if tool == "pmd":
            xml = ET.fromstring(scan.stdout)
            scanned = {Path(f.attrib["path"]) for f in xml.findall("{*}file")}
            if scanned != files:
                raise ValueError(f"{name}: PMD did not scan the staged corpus")
            version = xml.attrib["pmdVersion"]

    samples = {tool: [] for tool in commands}
    for i in range(runs):
        for tool in list(commands)[::1 if i % 2 == 0 else -1]:
            start = time.perf_counter()
            subprocess.run(commands[tool], stdout=subprocess.DEVNULL, check=True)
            samples[tool].append(time.perf_counter() - start)
    return dict(project=name, language=language, skipped=skipped, files=len(scanned), pmdVersion=version, seconds=samples,
                peakMiB=rss, **parity(reports["aplint"], reports["pmd"]))


def clone(name, repo, checkout):
    cmd = ["git", "clone", "--depth", "1"]
    if name in SCOPES:
        cmd.extend(["--filter=blob:none", "--sparse"])
    subprocess.run([*cmd, f"https://github.com/{repo}.git", checkout], check=True)
    if name in SCOPES:
        subprocess.run(["git", "-C", checkout, "sparse-checkout", "set", SCOPES[name]], check=True)


def stage(checkout, dest, name, language):
    aliases = {}
    paths = run("git", "-C", checkout, "ls-files", "-z", "--",
                SCOPES.get(name, ".")).split("\0")
    for rel in paths:
        suffix = Path(rel).suffix
        if suffix not in SUFFIXES[language]:
            continue
        source = checkout / rel
        if not source.resolve().is_relative_to(checkout):
            raise ValueError(f"Source outside checkout: {rel}")
        target = dest / rel
        if suffix in ALIASES:
            target = target.with_name(target.name + ALIASES[suffix])
            aliases[target.relative_to(dest).as_posix()] = rel
        if target.exists():
            raise ValueError(f"Staging name collision: {rel}")
        target.parent.mkdir(parents=True, exist_ok=True)
        shutil.copyfile(source, target)
    if not dest.exists():
        raise ValueError(f"No {language} files found for {name}")
    return aliases


def summary(report):
    rows = report["projects"]
    lines = ["## Apex duplicate detection", "",
             f"{report['aplint']} vs PMD {rows[0]['pmdVersion']} at {MINIMUM} tokens.",
             f"Mean of {report['runs']} fresh CLI runs after one warmup, including JVM startup "
             "and report generation. Peak RSS measured separately in MiB.", "",
             "Exact groups require equal token counts and all relative file ranges. "
             "Starts count distinct (file, start line) pairs regardless of grouping. "
             "Files rejected by the PMD lexer are excluded from both scans."]
    for language, projects in {"apex": rows, **report.get("languages", {})}.items():
        if language != "apex":
            label = {"javascript": "JavaScript", "typescript": "TypeScript", "html": "HTML",
                     "visualforce": "Visualforce", "xml": "XML"}[language]
            lines += ["", f"### {label} duplicate detection"]
        lines += ["", "| Project | Files | Excluded | aplint (s) | PMD (s) | Speedup | aplint RSS | PMD RSS |",
                  "|---|---:|---:|---:|---:|---:|---:|---:|"]
        for row in projects:
            a, p = (statistics.mean(row["seconds"][t]) for t in ("aplint", "pmd"))
            memory = " | ".join(f"{row['peakMiB'][t]:.1f}" if t in row["peakMiB"] else "-"
                                for t in ("aplint", "pmd"))
            lines.append(f"| {row['project']} | {row['files']} | {len(row['skipped'])} | "
                         f"{a:.4f} | {p:.4f} | {p/a:.2f}x | {memory} |")
        lines += ["", "| Project | aplint groups | PMD groups | Exact | aplint starts | PMD starts | Shared |",
                  "|---|---:|---:|---:|---:|---:|---:|"]
        for row in projects:
            counts = [str(row[k][t]) for k in ("groups", "starts") for t in ("aplint", "pmd", "matched")]
            lines.append(f"| {row['project']} | " + " | ".join(counts) + " |")
    return "\n".join(lines) + "\n"


def fixture(language):
    if language == "apex":
        return "class Example {" + "".join(f"Integer v{i} = {i};" for i in range(20)) + "}"
    if language in ("javascript", "typescript"):
        annotation = ": number" if language == "typescript" else ""
        return "".join(f"const v{i}{annotation} = {i};" for i in range(20))
    tag = "apex:page" if language == "visualforce" else "root"
    body = "".join(f"<p>value{i}</p>" for i in range(40))
    return f"<{tag}>{body}</{tag}>"


def smoke(root, languages, aplint, java, out):
    for language in languages:
        path = root / language
        path.mkdir(parents=True)
        for stem in ("First", "Second"):
            (path / (stem + SUFFIXES[language][0])).write_text(fixture(language))
        check = measure("fixture", path, aplint, java, out, 0, language, {})
        if any(check["groups"][key] != 1 for key in ("aplint", "pmd", "matched")):
            raise ValueError(f"Fixture mismatch: {check}")
    if len(languages) > 1:
        data = json.loads(run(aplint, "cpd", "--isolated", "--exit-zero", "--format", "json",
                              "--language", "all", root))
        if Counter(g["language"] for g in data) != Counter(languages):
            raise ValueError("Combined CPD fixture coverage failed")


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
    repos = dict(line.split() for line in (ROOT / "scripts/corpus.txt").read_text().splitlines()
                 if line.strip() and not line.startswith("#"))
    workloads = {"apex": list(repos)}
    # Pages also benchmarks older published binaries without --language.
    if "--language" in run(aplint, "cpd", "--help"):
        workloads.update(PROJECTS)
        repos.update(EXTRA_REPOS)
    elif os.environ.get("CPD_REQUIRE_ALL") == "1":
        raise ValueError("Expected a multi-language aplint binary")
    report["languages"] = {}
    with tempfile.TemporaryDirectory() as tmp:
        smoke(Path(tmp) / "fixture", list(workloads), aplint, java, out)
        for language, names in workloads.items():
            rows = report["projects"] if language == "apex" else []
            for name in names:
                print(f"Checking {name} ({language})", flush=True)
                checkout = corpus / name
                repo = repos[name]
                if not checkout.exists():
                    clone(name, repo, checkout)
                path = Path(tmp) / language / name
                aliases = stage(checkout, path, name, language)
                row = measure(name, path, aplint, java, out, runs, language, aliases)
                row.update(repo=repo, sha=run("git", "-C", checkout, "rev-parse", "HEAD"))
                rows.append(row)
            if language != "apex":
                report["languages"][language] = rows
    (out / "results.json").write_text(json.dumps(report, indent=2) + "\n")
    markdown = summary(report)
    (out / "summary.md").write_text(markdown, encoding="utf-8")
    print(markdown)


if __name__ == "__main__":
    main()
