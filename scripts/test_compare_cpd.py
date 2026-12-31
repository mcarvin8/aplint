import json
import tempfile
import unittest
from unittest.mock import patch
from pathlib import Path

from compare_cpd import groups, parity, rejected_files, stage, summary


class CPDParity(unittest.TestCase):
    def setUp(self):
        self.root = Path("corpus")
        self.sites = [
            dict(path=f"corpus/{folder}/A.cls", start_line=3, start_column=5,
                 end_line=21, end_column=6) for folder in ("one", "two")
        ]
        self.xml = """<pmd-cpd xmlns="urn:cpd">
          <duplication tokens="101">
            <file path="corpus/two/A.cls" line="3" column="5" endline="21" endcolumn="6"/>
            <file path="corpus/one/A.cls" line="3" column="5" endline="21" endcolumn="6"/>
          </duplication>
        </pmd-cpd>"""

    def compare(self, tokens=101, copies=1):
        data = json.dumps([dict(tokens=tokens, locations=self.sites)] * copies)
        return parity(groups(data, self.root, False), groups(self.xml, self.root, True))

    def test_order_independent_groups_preserve_paths_and_multiplicity(self):
        row = self.compare(copies=2)
        self.assertEqual(row["groups"]["matched"], 1)
        self.assertEqual(len(row["groups"]["onlyAplint"]), 1)
        self.assertEqual(row["starts"]["matched"], 2)

    def test_tokens_ranges_and_grouping_are_stricter_than_starts(self):
        self.assertEqual(self.compare(tokens=102)["groups"]["matched"], 0)
        self.sites[0]["end_column"] += 1
        self.assertEqual(self.compare()["groups"]["matched"], 0)
        self.assertEqual(self.compare()["starts"]["matched"], 2)
        self.sites.append(dict(self.sites[0], start_line=1))
        self.assertEqual(self.compare()["starts"]["onlyAplint"], [("one/A.cls", 1)])

    def test_empty_and_invalid_reports(self):
        self.assertFalse(groups("<pmd-cpd/>", self.root, True))
        self.assertFalse(groups("[]", self.root, False))
        for xml in ("<pmd/>", "<pmd-cpd><error/></pmd-cpd>"):
            with self.assertRaises(ValueError):
                groups(xml, self.root, True)
        with self.assertRaises(ValueError):
            self.compare(tokens=99)


    def test_only_accounted_lexer_failures_can_be_excluded(self):
        files = {Path("one.page"), Path("two.page")}
        xml = ('<pmd-cpd xmlns="urn:cpd"><file path="one.page"/>'
               '<error filename="two.page" msg="LexException: bad token"/></pmd-cpd>')
        self.assertEqual(rejected_files(xml, files), {Path("two.page")})
        for invalid in (xml.replace("two.page", "../outside.page"),
                        xml.replace("LexException", "IOException"),
                        xml.replace("one.page", "two.page"),
                        xml.replace('<file path="one.page"/>', "")):
            with self.assertRaises(ValueError):
                rejected_files(invalid, files)

    def test_staging_preserves_original_paths_and_isolates_languages(self):
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp).resolve()
            paths = ["one.cmp", "two.cjs", "three.mjs", "four.js", "five.ts"]
            for name in paths:
                (root / name).write_text(name)
            with patch("compare_cpd.run", return_value="\0".join(paths)):
                html = stage(root, root / "html", "demo", "html")
                js = stage(root, root / "js", "demo", "javascript")
                with self.assertRaises(ValueError):
                    stage(root, root / "xml", "demo", "xml")
            self.assertEqual(html, {"one.cmp.html": "one.cmp"})
            self.assertEqual(js, {"two.cjs.js": "two.cjs", "three.mjs.js": "three.mjs"})
            self.assertEqual(sorted(p.name for p in (root / "js").iterdir()),
                             ["four.js", "three.mjs.js", "two.cjs.js"])
            self.sites[0]["path"] = "corpus/one.cmp.html"
            data = json.dumps([dict(tokens=100, locations=self.sites)])
            result = groups(data, self.root, False, html)
            self.assertIn("one.cmp", [site[0] for site in next(iter(result))[1]])

    def test_summary_keeps_apex_and_separates_other_languages(self):
        counts = dict(aplint=1, pmd=1, matched=1)
        row = dict(project="demo", files=2, pmdVersion="7", skipped=[], peakMiB={},
                   seconds=dict(aplint=[1, 3], pmd=[4, 8]), groups=counts, starts=counts)
        report = dict(aplint="aplint test", runs=2, projects=[row])
        apex = summary(report)
        self.assertTrue(apex.startswith("## Apex duplicate detection"))
        report["languages"] = {"visualforce": [dict(row, skipped=["skipped.page"])]}
        combined = summary(report)
        self.assertTrue(combined.startswith(apex))
        self.assertIn("### Visualforce duplicate detection", combined)
        self.assertIn("| demo | 2 | 1 | 2.0000 | 6.0000 | 3.00x |", combined)


if __name__ == "__main__":
    unittest.main()
