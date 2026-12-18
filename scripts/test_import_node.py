import json
import tempfile
import unittest
from pathlib import Path

from import_node import CASES, sync


class ImportTests(unittest.TestCase):
    def setUp(self):
        tmp = tempfile.TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        self.root = Path(tmp.name)
        self.index = self.root / "index.json"
        self.index.write_text('[{"tag":"v0.1.9"}]')
        self.release = dict(draft=False, prerelease=False, published_at="2026-12-17",
                            tag_name="v0.1.10", assets=[dict(id=42, name="salesforce-comparison.json")])
        tool = dict(ms=[5], peakMiB=1, byRule={"A": 2}, findings=2)
        self.report = dict(tag="v0.1.10", runId="123", runs=1, node="24", plugin="5",
                           sf="2", aplint="0.7", results=[
                               dict(label=c, node=tool, sf=tool, delta={}) for c in CASES])

    def test_order_skip_and_replacement(self):
        sync(self.root, [self.release], lambda _: self.report)
        self.assertEqual(json.loads(self.index.read_text())[0]["tag"], "v0.1.10")
        sync(self.root, [self.release], self.fail)
        self.release["assets"][0]["id"] += 1
        self.report["runId"] = "124"
        sync(self.root, [self.release], lambda _: self.report)
        self.assertEqual(json.loads((self.root / "v0.1.10.json").read_text())["runId"], "124")

    def test_appexchange_report_requires_the_extra_case(self):
        self.report["schemaVersion"] = 2
        with self.assertRaisesRegex(ValueError, "Incomplete benchmark"):
            sync(self.root, [self.release], lambda _: self.report)
        self.report["results"].append(self.report["results"][0] | {"label": "AppExchange"})
        sync(self.root, [self.release], lambda _: self.report)
        saved = json.loads((self.root / "v0.1.10.json").read_text())
        self.assertEqual(saved["results"][-1]["label"], "AppExchange")

    def test_ignore_unpublished_and_missing(self):
        for changes in [dict(draft=True), dict(prerelease=True), dict(assets=[]), dict(tag_name="../x")]:
            sync(self.root, [self.release | changes], self.fail)

    def test_reject_partial_or_inconsistent(self):
        before = self.index.read_bytes()
        for changes in [dict(results=[]), dict(tag="v9.9.9"), dict(runs=2)]:
            with self.assertRaises(ValueError):
                sync(self.root, [self.release], lambda _: self.report | changes)
            self.assertEqual(self.index.read_bytes(), before)
            self.assertFalse((self.root / "v0.1.10.json").exists())
