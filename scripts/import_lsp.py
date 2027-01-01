"""Publish a complete Linux LSP comparison under its matching release tag."""
import argparse
import json
import math
import re
from pathlib import Path

TAG = re.compile(r"v(\d+)\.(\d+)\.(\d+)")
PROJECTS = {"apex-recipes", "fflib-apex-common", "NebulaLogger", "NPSP"}


def validate(report, tag):
    if not TAG.fullmatch(tag) or not report["platform"].startswith("Linux"):
        raise ValueError("Expected a stable release tag and Linux results")
    if report["samples"] < 1:
        raise ValueError("Missing samples")
    for project, mode in [(False, report), (True, report["project_mode"])]:
        if tag != "v" + mode["version"] or set(mode["projects"]) != PROJECTS:
            raise ValueError("Version or corpus mismatch")
        metrics = ["initialize", "first diagnostics", "restart to diagnostics",
                   "quickfix", "source.fixAll.aplint", "Flow cycle"]
        if project:
            metrics.extend(["Flow cycle through dependent", "Metadata initialize",
                            "Metadata Apex method", "Metadata Apex method through dependent"])
        for name, row in mode["projects"].items():
            single = report["projects"][name]
            if (row["revision"] != single["revision"] or row["classes"] != single["classes"]
                    or row["open_documents"] != min(row["classes"], 100)
                    or min(row["idle_kib"], row["open_kib"], row["open_documents"]) <= 0):
                raise ValueError(f"Invalid memory workload for {name}")
            for size in ("p10", "p50", "p95"):
                key = f"{name} {size}"
                for field in ("path", "bytes"):
                    if row["documents"][key][field] != single["documents"][key][field]:
                        raise ValueError(f"Different files for {key}")
            metrics.extend(f"{name} {op}" for op in
                           ("initialize", "first diagnostics", "signature", "reference", "p10", "p50", "p95"))
            if project:
                metrics.append(f"{name} reference through dependent")
        for name in metrics:
            metric = mode["metrics"][name]
            if not 0 < metric["p50_ms"] <= metric["p95_ms"] or not math.isfinite(metric["p95_ms"]):
                raise ValueError(f"Invalid latency for {name}")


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
