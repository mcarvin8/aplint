"""Compare the three opt-in Apex graph checks at terminal source lines."""

import argparse
from collections import Counter
import json
from pathlib import Path
import re
import shutil
import subprocess
import sys
import time
import tempfile

ROOT = Path(__file__).resolve().parents[1]
RULES = {
    "UnimplementedType": "GE001",
    "AvoidDatabaseOperationInLoop": "GE002",
    "AvoidMultipleMassSchemaLookups": "GE003",
}
# Pin the inputs and source scope, not a moving default branch.
PROJECTS = {
    "apex-recipes": ("trailheadapps/apex-recipes", "bb65610d64cf5e11e77801cb2567118b63b04da3", "."),
    "fflib-apex-common": ("apex-enterprise-patterns/fflib-apex-common",
                          "785a4d23ec874c9f4a1cba8666c3a770d6f8600c", "."),
    "NebulaLogger": ("jongpie/NebulaLogger", "b792ac8d8b4eb31b14a164a24951c3cb4125a616",
                     "nebula-logger/core"),
    "NPSP": ("SalesforceFoundation/NPSP", "f5072b44781e7f31cb396c6919cfa7d0ead0ec6a",
             "force-app"),
}
EXPECTED = Counter([
    ("GE001", "unusedcontract", 1),
    ("GE002", "worker", 4),
    ("GE002", "worker", 2),
    ("GE002", "entry", 26),
    ("GE003", "worker", 5),
])


def workspace(name, out):
    if name == "controls":
        return ROOT / "tests/fixtures/graph"
    repo, commit, scope = PROJECTS[name]
    dest = out / "sources" / name
    if not dest.exists():
        subprocess.run(["git", "init", "-q", dest], check=True)
        subprocess.run(["git", "-C", dest, "fetch", "-q", "--depth=1",
                        f"https://github.com/{repo}.git", commit], check=True)
        subprocess.run(["git", "-C", dest, "checkout", "-q", "--detach", commit], check=True)
    def git(*args):
        return subprocess.check_output(["git", "-C", dest, *args], text=True).strip()
    if git("rev-parse", "HEAD") != commit or git("status", "--porcelain"):
        raise ValueError(f"Expected a clean {name} checkout at {commit}")
    return dest / scope


def location(code, path, line):
    return code, Path(path.replace("\\", "/")).stem.lower(), line


def native_site(hit):
    if hit["code"] == "GE001":
        return location(hit["code"], hit["path"], hit["line"])
    # APLint reports at the caller. Use the final method:line in the witness.
    match = re.search(r"([\w]+)\.\w+:(\d+) -> (?:DML|Database|query|Schema)$", hit["message"])
    if not match:
        raise ValueError(f"Missing terminal operation in {hit}")
    return hit["code"], match[1].lower(), int(match[2])


def sf_site(hit):
    if hit["rule"] not in RULES:
        raise ValueError(f'{hit["rule"]}: {hit["message"][:240]}')
    loc = hit["locations"][hit["primaryLocationIndex"]]
    return location(RULES[hit["rule"]], loc["file"], loc["startLine"])


def compare(name, args):
    folder = workspace(name, args.out)
    if name not in ("NPSP", "NebulaLogger"):
        return run_pair(name, args, folder)
    # Keep both tools inside the same sample. A manifest would still let
    # aplint resolve files in the rest of the project's package directories.
    parts = (["adapter", "domain", "instrumentation", "selector", "service"]
             if name == "NPSP" else ["logger-engine"])
    with tempfile.TemporaryDirectory() as tmp:
        for part in parts:
            shutil.copytree(folder / "main" / part, Path(tmp) / part)
        return run_pair(name, args, Path(tmp))


def run_pair(name, args, folder):
    dest = args.out / name
    dest.mkdir(parents=True, exist_ok=True)
    start = time.monotonic()
    native = subprocess.run([args.aplint, "check", folder, "--isolated", "--select", "graph",
                             "--format", "json", "--exit-zero"], check=True, capture_output=True)
    (dest / "native.json").write_bytes(native.stdout)
    (dest / "native.log").write_bytes(native.stderr)
    a = Counter(map(native_site, json.loads(native.stdout)))
    elapsed = time.monotonic() - start
    report = dest / "sfge.json"
    report.unlink(missing_ok=True)
    command = [shutil.which("sf") or "sf", "code-analyzer", "run", "--workspace", folder]
    for rule in RULES:
        command.extend(["--rule-selector", "sfge:" + rule])
    start = time.monotonic()
    with (dest / "sfge.log").open("wb") as log:
        subprocess.run([*command, "--output-file", report], stdout=log, stderr=subprocess.STDOUT,
                       check=True)
    duration = time.monotonic() - start
    data = json.loads(report.read_bytes())
    b = Counter(map(sf_site, data["violations"]))
    log = (dest / "sfge.log").read_text(errors="replace").lower()
    partial = "timed out" in log or "from 0 entry point(s)" in log
    result = dict(project=name, versions=data["versions"], partial=partial,
                  aplint_seconds=elapsed, sfge_seconds=duration, matched=list((a & b).elements()),
                  aplint_only=list((a - b).elements()), sfge_only=list((b - a).elements()))
    print(json.dumps(result))
    if name == "controls" and (a != EXPECTED or b != EXPECTED):
        raise ValueError("Unexpected control results")
    return not partial


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--aplint", default="aplint")
    parser.add_argument("--out", type=Path, default=ROOT / "target/graph-comparison")
    parser.add_argument("--project", choices=["controls", *PROJECTS], action="append")
    args = parser.parse_args()
    ok = True
    for name in args.project or ["controls"]:
        try:
            if not compare(name, args):
                ok = False
        except (OSError, subprocess.CalledProcessError, ValueError, KeyError) as error:
            print(f"{name}: incomplete comparison: {error}", file=sys.stderr)
            ok = False
    return 0 if ok else 1


if __name__ == "__main__":
    sys.exit(main())
