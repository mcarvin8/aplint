import json
import tempfile
import unittest
from pathlib import Path
from unittest.mock import patch

from compare_appexchange import compare, summary


class AppExchangeTests(unittest.TestCase):
    def setUp(self):
        tmp = tempfile.TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        self.root = Path(tmp.name)
        file = str(self.root / "Example.cls")
        self.aplint = [dict(path=file, rule="Rule", line=3)]
        self.pmd = dict(files=[dict(filename=file, violations=[
            dict(rule="Rule", beginline=3), dict(rule="Rule", beginline=3),
            dict(rule="Rule", beginline=4)])], processingErrors=[],
            configurationErrors=[], pmdVersion="7.29.0")

    def compare(self):
        def write_report(command, stdout, check):
            self.assertTrue(check)
            report = self.aplint if "check" in command else self.pmd
            stdout.write(json.dumps(report).encode())

        with patch("compare_appexchange.sys.platform", "test"), patch(
                "compare_appexchange.subprocess.run", side_effect=write_report):
            row, _ = compare("example", self.root, "aplint", ["java"], self.root, {"Rule": "AL001"})
        return row

    def test_repeats_and_adjacent_lines(self):
        row = self.compare()
        self.assertEqual(row["matched"]["Rule"], 1)
        self.assertEqual(row["onlyPMD"]["Rule"], 2)
        self.assertEqual([d["line"] for d in row["differences"]["onlyPMD"]], [3, 4])
        row.update(seconds={"aplint": [1, 1], "pmd": [3, 5]}, repo="a/b", sha="abc")
        report = dict(projects=[row], fixtures=row, runs=2, engine="0.48", aplint="aplint")
        text = summary(report, {"Rule": "AL001"})
        self.assertIn("4.0x", text)
        self.assertIn("33.3%", text)

    def test_ignore_parse_failures_on_both_sides(self):
        self.pmd["processingErrors"] = [dict(filename=self.aplint[0]["path"], message="ParseException")]
        row = self.compare()
        self.assertEqual(row["skipped"], ["Example.cls"])
        self.assertFalse(row["matched"] or row["onlyPMD"] or row["onlyAplint"])

    def test_engine_failures_are_fatal(self):
        for field in ("configurationErrors", "processingErrors"):
            with self.subTest(field=field), self.assertRaises(ValueError):
                self.pmd[field] = [{"message": "engine failed"}]
                self.compare()
            self.pmd[field] = []

    def test_unknown_rule_is_fatal(self):
        self.aplint[0]["rule"] = "Unknown"
        with self.assertRaisesRegex(ValueError, "Unexpected rules"):
            self.compare()
