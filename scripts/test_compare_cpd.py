import json
import unittest
from pathlib import Path

from compare_cpd import groups, parity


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


if __name__ == "__main__":
    unittest.main()
