import subprocess
import tempfile
import unittest
from pathlib import Path
from unittest.mock import patch

import benchmark_metadata as bench


def finding(path, code="MD006", message="Missing PropertyController"):
    return dict(path=path, code=code, message=message, severity="warning", line=1, column=2)


class MetadataBenchmark(unittest.TestCase):
    def test_stats_and_cache_integrity(self):
        result = subprocess.CompletedProcess([], 0, "[]", "Checked 5 files with 10 rules in 2ms")
        with patch.object(subprocess, "run", return_value=result):
            def scan():
                return bench.run("aplint", Path("."), "src", cached=True)[0]

            with self.assertRaisesRegex(ValueError, "cache"):
                scan()
            result.stderr += "\nCache: hits=3, partial=0, misses=2"
            self.assertEqual(scan()["cache"], dict(hits=3, partial=0, misses=2))
            for invalid in ("Checked 0 files with 10 rules", "Checked 5 files with 9 rules",
                            "Checked 3 files with 10 rules"):
                result.stderr = invalid + "\nCache: hits=3, partial=0, misses=2"
                with self.assertRaises(ValueError):
                    scan()
            result.stderr = "aplint: cache bypassed"
            with self.assertRaises(RuntimeError):
                scan()

    def test_seeded_controls_require_all_rules_and_repair(self):
        findings = [finding(path, code) for path, codes in bench.EXPECTED.items() for code in codes]
        self.assertEqual(sorted(d["code"] for d in findings), [f"MD{i:03}" for i in range(1, 11)])
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            with patch.object(bench, "run", return_value=({}, findings[:-1])):
                with self.assertRaisesRegex(ValueError, "Seeded"):
                    bench.controls(None, root)
            with patch.object(bench, "run", return_value=({}, findings)):
                with self.assertRaisesRegex(ValueError, "Repaired"):
                    bench.controls(None, root)

    def test_diagnostic_comparison_keeps_duplicates_and_locations(self):
        a, b = finding("a"), finding("b")
        self.assertEqual(bench.identity([a, b]), bench.identity([b, a]))
        self.assertNotEqual(bench.identity([a, a]), bench.identity([a]))
        self.assertNotEqual(bench.identity([a]), bench.identity([dict(a, column=3)]))

    @patch.object(bench, "MEMORY", False)
    def test_rename_detects_stale_cache_and_restores_source(self):
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp) / "lwc-dreamhouse"
            source = root / "force-app/classes/PropertyController.cls"
            source.parent.mkdir(parents=True)
            source.write_text("class PropertyController {}", encoding="utf-8")
            hit = finding("force-app/lwc/propertyCarousel/propertyCarousel.js")
            stale = True

            def fake_run(binary, cwd, scope, cached=False, **kwargs):
                sample = dict(ms=2, files=1, cache=dict(hits=0, partial=0, misses=1))
                return sample, [] if source.exists() or (cached and stale) else [hit]

            with patch.object(bench, "run", side_effect=fake_run):
                with self.assertRaisesRegex(ValueError, "Rename cache"):
                    bench.benchmark(None, root, 2)
                self.assertTrue(source.is_file())
                stale = False
                result = bench.benchmark(None, root, 2)
            self.assertTrue(source.is_file())
            self.assertEqual(result["affected_callers"], 1)
            self.assertEqual(result["added_by_rule"], {"MD006": 1})
            for mode in result["modes"].values():
                self.assertEqual(len(mode["samples"]), 2)
            text = bench.summary(dict(projects=[result], controls=[], version="test", runs=2))
            self.assertIn("lwc-dreamhouse", text)
