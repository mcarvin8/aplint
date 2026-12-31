"""End-to-end metadata benchmarks and reference checks. Python 3.10+, Git and aplint."""
import argparse
from collections import Counter
import json
import os
from pathlib import Path
import platform
import re
import statistics
import subprocess
import sys
import tempfile
from time import perf_counter_ns

# Repository, audit revision, scan root, manifest bundle and its imported class.
PROJECTS = {
    "apex-recipes": ("trailheadapps/apex-recipes", "a37f4c18d50745de2aa9f67ea57f0f72bc764ae5",
                     "force-app", "formattedRecipeDisplay", "FormattedRecipeDisplayController"),
    "NebulaLogger": ("jongpie/NebulaLogger", "b792ac8d8b4eb31b14a164a24951c3cb4125a616",
                     "nebula-logger", "logBatchPurge", "LoggerSObjectMetadata"),
    "NPSP": ("SalesforceFoundation/NPSP", "f5072b44781e7f31cb396c6919cfa7d0ead0ec6a",
             "force-app", "batchProgress", "UTIL_BatchJobProgress_CTRL"),
    "lwc-recipes": ("trailheadapps/lwc-recipes", "d8585027681f2889f154eb4e06b8071262ff682b",
                    "force-app", "apexImperativeMethod", "ContactController"),
    "lwc-dreamhouse": ("trailheadapps/dreamhouse-lwc", "3352f7cc61d3ad00ad1cd822822d11a07a9188bb",
                       "force-app", "propertyCarousel", "PropertyController"),
}
MEMORY = sys.platform == "linux" and Path("/usr/bin/time").is_file()
CONFIG = """select = ["metadata"]
[metadata]
complete-apex-classes = true
complete-custom-objects = true
complete-custom-fields = true
complete-flows = true
"""
MANIFEST = ("<Package><types><members>{}</members>"
            "<name>LightningComponentBundle</name></types></Package>")
EXPECTED = {
    "src/Team.permissionset-meta.xml": ["MD001", "MD002", "MD003"],
    "src/Caller.flow-meta.xml": ["MD004", "MD005"],
    "src/lwc/probe/probe.js": ["MD006", "MD007", "MD008", "MD009", "MD010"],
}


def checkout(root, name, sources):
    repo, revision, *_ = PROJECTS[name]
    remote = f"https://github.com/{repo}.git"
    if sources:
        remote = next((base / name for base in sources if (base / name).is_dir()), None)
        if not remote:
            raise ValueError(f"No local checkout for {name}")
    # Always create a private worktree. Never rename files in a supplied checkout.
    def git(*args):
        subprocess.run(["git", "-c", "core.longpaths=true", "-c", "core.autocrlf=false",
                        *args], cwd=root, check=True, timeout=180)
    git("init", "-q")
    git("fetch", "-q", "--no-tags", "--depth=1", remote, revision)
    git("checkout", "-q", "--detach", revision)


def run(binary, root, scope, *, cached=False, manifest=False, default=False, memory=False):
    args = [binary, "check", scope, "--stats", "--format", "json", "--exit-zero"]
    args += ["--isolated"] if default else ["--config", "../metadata.toml"]
    if cached:
        args.append("--cache")
    if manifest:
        args.extend(["--manifest", "../package.xml"])
    rss = root.parent / "rss.txt"
    if memory:
        args = ["/usr/bin/time", "-f", "%M", "-o", rss, *args]
    start = perf_counter_ns()
    result = subprocess.run(args, cwd=root, capture_output=True, encoding="utf-8", timeout=180)
    elapsed = (perf_counter_ns() - start) / 1e6
    if result.returncode or "aplint:" in result.stderr:
        raise RuntimeError(f"Scan failed in {root.name}: {result.stderr}")
    stats = re.search(r"Checked (\d+) files with (\d+) rules", result.stderr)
    if not stats or int(stats[1]) == 0:
        raise ValueError(f"Empty scan or invalid stats: {result.stderr}")
    files, rules = map(int, stats.groups())
    if not default and rules != sum(map(len, EXPECTED.values())):
        raise ValueError(f"Expected the ten metadata rules, got {rules}")
    sample = dict(ms=round(elapsed, 3), files=files, rules=rules)
    if memory:
        sample["peak_kib"] = int(rss.read_text().strip())
    if cached:
        counts = re.search(r"Cache: hits=(\d+), partial=(\d+), misses=(\d+)", result.stderr)
        if not counts or sum(map(int, counts.groups())) != files:
            raise ValueError(f"Invalid cache statistics: {result.stderr}")
        sample["cache"] = dict(zip(("hits", "partial", "misses"), map(int, counts.groups())))
    findings = json.loads(result.stdout)
    if not isinstance(findings, list):
        raise ValueError("Expected a JSON diagnostic list")
    return sample, findings


def require_equal(actual, expected, label):
    if actual != expected:
        raise ValueError(f"{label}: expected {str(expected)[:800]}, got {str(actual)[:800]}")


def identity(findings):
    return sorted((Path(d["path"]).as_posix(), d["line"], d["column"], d["code"],
                   d["severity"], d["message"]) for d in findings)


def controls(binary, root):
    """Require each code once in a deliberately broken project and zero after repairs."""
    def write(name, text):
        path = root / name
        path.parent.mkdir(parents=True, exist_ok=True)
        path.write_text(text, encoding="utf-8")

    write("sfdx-project.json", '{"packageDirectories":[{"path":"src"}]}')
    write("src/Team.permissionset-meta.xml", """<PermissionSet>
<classAccesses><apexClass>Deleted</apexClass></classAccesses>
<objectPermissions><object>Item__c</object></objectPermissions>
<fieldPermissions><field>Account.Color__c</field></fieldPermissions>
</PermissionSet>""")
    write("src/Caller.flow-meta.xml", """<Flow>
<actionCalls><actionType>apex</actionType><actionName>Deleted</actionName></actionCalls>
<subflows><flowName>Child</flowName></subflows>
</Flow>""")
    write("src/lwc/probe/probe.js", """import a from '@salesforce/apex/Deleted.run';
import b from '@salesforce/apex/Service.missing';
import c from '@salesforce/apex/Service.hidden';
import d from '@salesforce/schema/Item__c';
import e from '@salesforce/schema/Account.Color__c';
""")
    write("src/Service.cls", "public class Service {public static void hidden() {}}")
    broken = run(binary, root, "src")[1]
    expected = sorted((path, code) for path, codes in EXPECTED.items() for code in codes)
    require_equal(sorted((Path(d["path"]).as_posix(), d["code"]) for d in broken),
                  expected, "Seeded references")
    require_equal(identity(run(binary, root, "src", cached=True)[1]), identity(broken), "Seed cache")
    write("src/Deleted.cls", "public class Deleted {@AuraEnabled public static void run() {}}")
    write("src/Service.cls", """public class Service {
        @AuraEnabled public static void hidden() {}
        @AuraEnabled public static void missing() {}
    }""")
    write("src/objects/Item__c/Item__c.object-meta.xml", "<CustomObject/>")
    write("src/objects/Account/fields/Color__c.field-meta.xml", "<CustomField/>")
    write("src/Child.flow-meta.xml", "<Flow/>")
    for cached in (True, False):
        require_equal(run(binary, root, "src", cached=cached)[1], [], "Repaired references")
    return broken


def measured(binary, root, scope, runs, expected, **flags):
    # Collect RSS separately so the GNU time wrapper isn't part of the timed samples.
    probe, actual = run(binary, root, scope, memory=MEMORY, **flags)
    require_equal(identity(actual), identity(expected), "Warmup diagnostics")
    samples = []
    for _ in range(runs):
        sample, actual = run(binary, root, scope, **flags)
        require_equal(identity(actual), identity(expected), "Timed diagnostics")
        require_equal(sample["files"], probe["files"], "Files checked")
        samples.append(sample)
    return dict(median_ms=statistics.median(s["ms"] for s in samples),
                peak_kib=probe.get("peak_kib"), samples=samples)


def benchmark(binary, root, runs, reference=None):
    repo, revision, scope, bundle, target = PROJECTS[root.name]
    (root.parent / "package.xml").write_text(MANIFEST.format(bundle), encoding="utf-8")
    [source] = (root / scope).rglob(target + ".cls")
    renamed = source.with_name("BenchmarkRenamed" + source.name)
    if renamed.exists():
        raise ValueError(f"Unexpected existing target: {renamed}")
    clean = run(binary, root, scope)[1]
    scoped = run(binary, root, scope, manifest=True)[1]
    require_equal(identity(scoped), identity([d for d in clean if Path(d["path"]).parent.name == bundle]),
                  "Manifest scope")
    modes = {}
    if reference:
        for label, exe in (("reference_default", reference), ("current_default", binary)):
            expected = run(exe, root, scope, default=True)[1]
            modes[label] = measured(exe, root, scope, runs, expected, default=True)
    modes["uncached"] = measured(binary, root, scope, runs, clean)
    modes["cached"] = measured(binary, root, scope, runs, clean, cached=True)
    modes["manifest"] = measured(binary, root, scope, runs, scoped, manifest=True)
    # The first cached scan after each rename must see a changed target, not a warm broken tree.
    samples = []
    peak = None
    for trial in range(runs + 1):
        source.rename(renamed)
        try:
            sample, changed = run(binary, root, scope, cached=True, memory=MEMORY and trial == 0)
            if trial:
                samples.append(sample)
            else:
                peak = sample.get("peak_kib")
            require_equal(identity(changed), identity(run(binary, root, scope)[1]), "Rename cache")
            scoped_changed = run(binary, root, scope, manifest=True)[1]
            require_equal(identity(scoped_changed),
                          identity([d for d in changed if Path(d["path"]).parent.name == bundle]),
                          "Changed manifest")
            if not any(d["code"] == "MD006" and target in d["message"] for d in scoped_changed):
                raise ValueError(f"{bundle} did not detect removal of {target}")
        finally:
            renamed.rename(source)
        require_equal(identity(run(binary, root, scope, cached=True)[1]), identity(clean), "Restored cache")
    modes["rename"] = dict(median_ms=statistics.median(s["ms"] for s in samples),
                           peak_kib=peak, samples=samples)
    added = Counter(identity(changed)) - Counter(identity(clean))
    return dict(name=root.name, repo=repo, revision=revision, scope=scope, bundle=bundle,
                target=target, modes=modes, findings=clean, added_by_rule=dict(Counter(d[3] for d in added.elements())),
                affected_callers=len({d[0] for d in added}))


def summary(report):
    lines = ["## Metadata validation", "",
             f"aplint {report['version']} | {report['runs']} timed runs per scenario | "
             f"{len(report['controls'])} seeded findings, zero after repair", "",
             "| Project | Uncached | Cached | Manifest | Rename | Full / scoped files | "
             "Cache hits / misses | Peak MiB | Changed callers | Review |",
             "|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|"]
    for project in report["projects"]:
        modes = project["modes"]
        times = " | ".join(f"{modes[k]['median_ms']:.1f}" for k in ("uncached", "cached", "manifest", "rename"))
        cache = modes["cached"]["samples"][0]["cache"]
        peak = modes["uncached"]["peak_kib"]
        rss = f"{peak / 1024:.1f}" if peak else "n/a"
        lines.append(f"| {project['name']} | {times} | {modes['uncached']['samples'][0]['files']} / "
                     f"{modes['manifest']['samples'][0]['files']} | {cache['hits']} / {cache['misses']} | "
                     f"{rss} | {project['affected_callers']} | {len(project['findings'])} |")
    lines.extend(["", "Median CLI milliseconds. Peak RSS is from a separate uncached run. "
                  "Review counts are diagnostics on pinned source, not confirmed false positives."])
    if "reference" in report:
        lines.extend(["", f"Default checks without metadata opt-in vs {report['reference']} (median ms)",
                      "", "| Project | Reference | Current |", "|---|---:|---:|"])
        for project in report["projects"]:
            modes = project["modes"]
            lines.append(f"| {project['name']} | {modes['reference_default']['median_ms']:.1f} | "
                         f"{modes['current_default']['median_ms']:.1f} |")
    return "\n".join(lines)


def version(exe):
    return subprocess.check_output([exe, "--version"], text=True).strip().removeprefix("aplint ")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("binary", type=Path)
    parser.add_argument("--runs", type=int, default=5)
    parser.add_argument("--corpus", type=Path, action="append", default=[],
                        help="Search these directories for local Git repositories instead of fetching GitHub")
    parser.add_argument("--project", choices=PROJECTS, action="append")
    parser.add_argument("--reference", type=Path, help="Also compare default scans to this aplint binary")
    parser.add_argument("--output", type=Path, default=Path("target/metadata-results.json"))
    args = parser.parse_args()
    if args.runs < 1:
        parser.error("--runs must be positive")
    binary = args.binary.resolve()
    reference = args.reference.resolve() if args.reference else None
    report = dict(version=version(binary), platform=platform.platform(), runs=args.runs,
                  commit=os.environ.get("GITHUB_SHA"), projects=[])
    if reference:
        report["reference"] = version(reference)
    with tempfile.TemporaryDirectory() as tmp:
        base = Path(tmp)
        (base / "metadata.toml").write_text(CONFIG, encoding="utf-8")
        report["controls"] = controls(binary, base / "controls")
        for name in args.project or PROJECTS:
            print(f"Measuring {name}", file=sys.stderr)
            root = base / name
            root.mkdir()
            checkout(root, name, [p.resolve() for p in args.corpus])
            report["projects"].append(benchmark(binary, root, args.runs, reference))
    args.output.parent.mkdir(parents=True, exist_ok=True)
    args.output.write_text(json.dumps(report, indent=2) + "\n", encoding="utf-8")
    print(summary(report))
    if any(p["findings"] for p in report["projects"]):
        raise SystemExit("Unexpected findings on pinned projects. Review the JSON report.")


if __name__ == "__main__":
    main()
