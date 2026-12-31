import json
from pathlib import Path
from tempfile import TemporaryDirectory
import unittest

from benchmark_metadata import EXPECTED, PROJECTS
from import_metadata import MODES, publish, validate


def fixture(version="1.0.0"):
    controls = [dict(path=path, code=code) for path, codes in EXPECTED.items() for code in codes]
    projects = []
    for name, (repo, revision, scope, bundle, target) in PROJECTS.items():
        modes = {}
        for mode in MODES:
            sample = dict(ms=2, cache={"hits": 1}, files=1 if mode == "manifest" else 10, rules=len(controls))
            modes[mode] = dict(median_ms=2, peak_kib=100, samples=[sample])
        projects.append(dict(name=name, repo=repo, revision=revision, scope=scope, bundle=bundle,
                             target=target, modes=modes, findings=[], added_by_rule={"MD006": 1},
                             affected_callers=1))
    return dict(version=version, reference="0.13.3", platform="Linux", projects=projects,
                controls=controls, runs=1)


class MetadataImport(unittest.TestCase):
    def test_release_history(self):
        with TemporaryDirectory() as tmp:
            source = Path(tmp) / "report.json"
            site = Path(tmp) / "metadata"
            for run, version in enumerate(["1.10.0", "1.9.0", "1.10.0"], 1):
                source.write_text(json.dumps(fixture(version)))
                publish(source, site, "v" + version, run)
            self.assertEqual(json.loads((site / "index.json").read_text()), ["v1.10.0", "v1.9.0"])
            self.assertEqual(json.loads((site / "v1.10.0.json").read_text())["run_id"], 3)
            with self.assertRaises(ValueError):
                publish(source, site, "v2.0.0", 4)
            self.assertFalse((site / "v2.0.0.json").exists())

    def test_invalid_reports(self):
        for change in (
            lambda r: r.update(version="1.0.0-beta"),
            lambda r: r["controls"].pop(),
            lambda r: r["projects"].pop(),
            lambda r: r["projects"][0].update(revision="other"),
            lambda r: r["projects"][0]["added_by_rule"].clear(),
            lambda r: r["projects"][0]["modes"]["cached"]["samples"][0].pop("cache"),
            lambda r: r["projects"][0]["modes"].pop("cached"),
            lambda r: r["projects"][0]["modes"]["cached"].update(median_ms=3),
            lambda r: r["projects"][0]["modes"]["manifest"]["samples"][0].update(files=2),
        ):
            report = fixture()
            change(report)
            with self.subTest(change=change), self.assertRaises(ValueError):
                validate(report, "v" + report["version"])
