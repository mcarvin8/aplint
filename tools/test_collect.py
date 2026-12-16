"""Run with python -m unittest discover -s tools."""
import tempfile
import unittest
from pathlib import Path

from collect import regex_report, per_rule


REPORT = """## aplint vs Salesforce Regex

aplint test vs code-analyzer-regex-engine 0.41.0 on Node

Geometric mean speedup across projects is 2.35x.

| Rule | Both tools | Only Regex | Only aplint |
|---|---:|---:|---:|
|NoMixedIndentation|8|1|1|
|NoTrailingWhitespace|0|0|0|
"""


class RegexReportTest(unittest.TestCase):
    def test_legacy(self):
        flows = {'summary': 'Flow only'}
        self.assertIsNone(regex_report(flows))
        self.assertEqual(flows['summary'], 'Flow only')

    def test_incomplete_report(self):
        with self.assertRaises(ValueError):
            regex_report({'summary': '## aplint vs Salesforce Regex'})

    def test_combined_and_standalone(self):
        flows = {'summary': 'Flow only\n\n' + REPORT}
        result = regex_report(flows)
        self.assertEqual(flows['summary'], 'Flow only')
        self.assertEqual(result['version'], '0.41.0')
        self.assertEqual(result['speedup_geomean'], 2.35)
        self.assertEqual(result['agreement'], {'matched': 8, 'differ': 2, 'pct': 80})
        rows = per_rule(result['summary'], 'Rule', 'Both tools', ['Only Regex', 'Only aplint'])
        self.assertIsNone(rows['NoTrailingWhitespace']['pct'])
        with tempfile.TemporaryDirectory() as directory:
            Path(directory, 'summary.md').write_text(REPORT, encoding='utf-8')
            self.assertEqual(regex_report(flows, directory), result)
