"""Validate and publish one Linux metadata benchmark report for GitHub Pages."""

import argparse
import json
import math
from pathlib import Path
import re
import statistics

from benchmark_metadata import EXPECTED, PROJECTS

TAG = re.compile(r"v(\d+)\.(\d+)\.(\d+)")
MODES = {"uncached", "cached", "manifest", "rename", "reference_default", "current_default"}


def validate(report, tag):
    if not TAG.fullmatch(tag) or tag != "v" + report["version"]:
        raise ValueError("Expected a matching stable release tag")
    if report["reference"] != "0.13.3" or not report["platform"].startswith("Linux"):
        raise ValueError("Unexpected reference or platform")
    expected = sorted((path, code) for path, codes in EXPECTED.items() for code in codes)
    if sorted((d["path"], d["code"]) for d in report["controls"]) != expected:
        raise ValueError("Missing or unexpected reference controls")
    if sorted(p["name"] for p in report["projects"]) != sorted(PROJECTS):
        raise ValueError("Unexpected benchmark projects")
    for project in report["projects"]:
        name = project["name"]
        workload = tuple(project[k] for k in ("repo", "revision", "scope", "bundle", "target"))
        if workload != PROJECTS[name] or set(project["modes"]) != MODES:
            raise ValueError(f"Unexpected workload for {name}")
        if project["added_by_rule"].get("MD006", 0) < 1 or project["affected_callers"] < 1:
            raise ValueError(f"Missing rename diagnostics for {name}")
        if not isinstance(project["findings"], list):
            raise ValueError(f"Invalid findings for {name}")
        files = {}
        for mode, result in project["modes"].items():
            samples = result["samples"]
            times = [s["ms"] for s in samples]
            if (not times or len(times) != report["runs"] or result["peak_kib"] <= 0
                    or any(not math.isfinite(t) or t <= 0 for t in times)
                    or statistics.median(times) != result["median_ms"]):
                raise ValueError(f"Invalid measurements for {name} {mode}")
            files[mode] = samples[0]["files"]
            if any(s["files"] != files[mode] or s["files"] <= 0 for s in samples):
                raise ValueError(f"Inconsistent file counts for {name} {mode}")
            if not mode.endswith("_default") and any(s["rules"] != len(expected) for s in samples):
                raise ValueError(f"Unexpected rule count for {name} {mode}")
        for sample in project["modes"]["cached"]["samples"]:
            if not 0 <= sample.get("cache", {}).get("hits", -1) <= sample["files"]:
                raise ValueError(f"Invalid cache hits for {name}")
        if files["manifest"] != 1 or not files["cached"] == files["uncached"] == files["rename"]:
            raise ValueError(f"Unexpected scan scope for {name}")


def publish(source, directory, tag, run_id):
    report = json.loads(source.read_text(encoding="utf8"))
    validate(report, tag)
    report["run_id"] = run_id
    directory.mkdir(parents=True, exist_ok=True)
    (directory / f"{tag}.json").write_text(json.dumps(report, indent=2, allow_nan=False) + "\n",
                                           encoding="utf8")
    versions = [p.stem for p in directory.glob("v*.json") if TAG.fullmatch(p.stem)]
    versions.sort(key=lambda v: tuple(map(int, TAG.fullmatch(v).groups())), reverse=True)
    (directory / "index.json").write_text(json.dumps(versions, indent=2) + "\n", encoding="utf8")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("source", type=Path)
    parser.add_argument("directory", type=Path)
    parser.add_argument("tag")
    parser.add_argument("run_id", type=int)
    args = parser.parse_args()
    publish(args.source, args.directory, args.tag, args.run_id)
