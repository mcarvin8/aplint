"""Import completed public aplint-node benchmarks into a gh-pages checkout."""
import json
import math
import re
import sys
from pathlib import Path
from urllib.request import urlopen

REPO = "mcarvin8/aplint-node"
ASSET = "salesforce-comparison.json"
CASES = {"Single class", "Apex", "Flow", "Regex", "Combined", "Large Apex", "Broad PMD baseline"}


def fetch(url):
    with urlopen(url, timeout=45) as response:
        return json.loads(response.read(2_000_000))


def version(tag):
    return tuple(map(int, tag[1:].split(".")))


def validate(data, tag):
    if data["tag"] != tag or not re.fullmatch("[0-9]+", data["runId"]):
        raise ValueError("Invalid release metadata")
    if not all(isinstance(data[k], str) and data[k] for k in ("plugin", "node", "sf", "aplint")):
        raise ValueError("Missing tool versions")
    rows = data["results"]
    schema = data.get("schemaVersion", 1)
    if schema not in (1, 2):
        raise ValueError("Unsupported Node benchmark schema")
    expected = CASES if schema == 1 else CASES | {"AppExchange"}
    if len(rows) != len(expected) or {r["label"] for r in rows} != expected:
        raise ValueError("Incomplete benchmark")
    for row in rows:
        for tool in ("node", "sf"):
            result = row[tool]
            samples = result["ms"]
            if not samples or len(samples) != data["runs"] or not all(
                math.isfinite(n) and n > 0 for n in [*samples, result["peakMiB"]]
            ):
                raise ValueError("Invalid samples")
            if sum(result["byRule"].values()) != result["findings"]:
                raise ValueError("Invalid totals")
        a, b = row["node"]["byRule"], row["sf"]["byRule"]
        if row["delta"] != {k: a.get(k, 0) - b.get(k, 0)
                            for k in a.keys() | b.keys() if a.get(k, 0) != b.get(k, 0)}:
            raise ValueError("Invalid finding differences")


def sync(directory, releases, download=fetch):
    index = directory / "index.json"
    entries = {r["tag"]: r for r in json.loads(index.read_text())}
    updates = {}
    for release in releases:
        tag = release["tag_name"]
        if release["draft"] or release["prerelease"] or not re.fullmatch(r"v\d+\.\d+\.\d+", tag):
            continue
        asset = next((a for a in release["assets"] if a["name"] == ASSET), None)
        if not asset or entries.get(tag, {}).get("asset") == asset["id"]:
            continue
        report = download(f"https://github.com/{REPO}/releases/download/{tag}/{ASSET}")
        validate(report, tag)
        updates[tag] = report
        entries[tag] = dict(tag=tag, date=release["published_at"][:10], asset=asset["id"])
    if updates:
        for tag, report in updates.items():
            (directory / f"{tag}.json").write_text(json.dumps(report, indent=2) + "\n")
        ordered = [entries[t] for t in sorted(entries, key=version, reverse=True)]
        index.write_text(json.dumps(ordered, indent=2) + "\n")


if __name__ == "__main__":
    sync(Path(sys.argv[1]), fetch(f"https://api.github.com/repos/{REPO}/releases?per_page=100"))
