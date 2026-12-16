"""Declare NPSP's managed packages in the comparison checkout for both linters."""

import json
import sys
from pathlib import Path

NAMESPACES = ("npe01", "npo02", "npe03", "npe4", "npe5")


def configure(project):
    config = json.loads(project.read_text(encoding="utf-8"))
    dependencies = config.setdefault("plugins", {}).setdefault("dependencies", [])
    existing = {(dep.get("namespace") or "").casefold() for dep in dependencies}
    missing = [ns for ns in NAMESPACES if ns not in existing]
    if missing:
        dependencies.extend({"namespace": ns} for ns in missing)
        project.write_text(json.dumps(config, indent=2) + "\n", encoding="utf-8")


if __name__ == "__main__":
    configure(Path(sys.argv[1]) / "sfdx-project.json")
