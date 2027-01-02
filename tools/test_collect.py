"""Run with python -m unittest discover -s tools."""
import json
import tempfile
import unittest
from pathlib import Path

from collect import cpd_report, appexchange_report, regex_report, per_rule, rule_catalog, rule_counts, lwc_report, aura_report, lwc_ts_report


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


class AppExchangeTests(unittest.TestCase):
    def setUp(self):
        tmp = tempfile.TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        self.root = Path(tmp.name)
        self.rules = [dict(name='Example', category='appexchange', code='AL001'),
                      dict(name='Unused', category='appexchange', code='AL002')]
        self.data = dict(aplint='aplint 1.0.0', engine='0.48.0',
                         fixtures=dict(matched={'Example': 100, 'Unused': 1}, pmdVersion='7.29.0'),
                         projects=[dict(seconds=dict(pmd=[4, 4], aplint=[1, 1]),
                                        matched={'Example': 3}, onlyPMD={}, onlyAplint={'Example': 1}),
                                   dict(seconds=dict(pmd=[2, 2], aplint=[2, 2]),
                                        matched={}, onlyPMD={}, onlyAplint={})])
        (self.root / 'summary.md').write_text('report', encoding='utf-8')
        (self.root / 'results.json').write_text(json.dumps(self.data), encoding='utf-8')

    def test_only_real_projects_count(self):
        result, rows = appexchange_report(self.root, self.rules, '1.0.0')
        self.assertEqual(result['speedup_geomean'], 2)
        self.assertEqual(result['agreement'], dict(matched=3, differ=1, pct=75))
        self.assertEqual(rows['AL001']['pct'], 75)
        self.assertIsNone(rows['AL002']['pct'])

    def test_older_release(self):
        self.assertEqual(appexchange_report(None, [], '0.7.1'), (None, {}))

    def test_reject_missing_or_stale_results(self):
        with self.assertRaises(ValueError):
            appexchange_report(None, self.rules, '1.0.0')
        with self.assertRaises(ValueError):
            appexchange_report(self.root, self.rules, '1.0.1')


class RuleCatalogTest(unittest.TestCase):
    def test_release_export_and_legacy_runs(self):
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            rules = [{'code': 'AL001'}, {'code': 'AL999'}]
            self.assertNotIn('fixable', rule_catalog('old', rules, root, root))
            export = root / 'fixable.json'
            export.write_text(json.dumps([rules[1]]))
            catalog = rule_catalog('new', rules, root, root)
            self.assertEqual(catalog['fixable'], ['AL999'])
            (root / 'rules.json').write_text(json.dumps(catalog))
            export.unlink()
            self.assertEqual(rule_catalog('new', rules, root, root), catalog)
            self.assertNotIn('fixable', rule_catalog('old', rules, root, root))
            export.write_text('[]')
            self.assertEqual(rule_catalog('new', rules, root, root)['fixable'], [])
            export.write_text('[{"code":"unknown"}]')
            with self.assertRaises(ValueError):
                rule_catalog('new', rules, root, root)


class RuleCountsTest(unittest.TestCase):
    def test_lwc_does_not_inflate_apex_or_regex_counts(self):
        rules = [dict(category=c) for c in ('security', 'design', 'flow', 'regex', 'appexchange')]
        self.assertEqual(rule_counts(rules)['lwc_rules'], 0)
        rules.extend([dict(category='lwc')] * 3)
        self.assertEqual(rule_counts(rules), dict(apex_rules=2, flow_rules=1, regex_rules=1,
                                                  appexchange_rules=1, lwc_rules=3, aura_rules=0, metadata_rules=0, graph_rules=0))
        counts = rule_counts([dict(category="metadata", code="MD001"),
                              dict(category="graph", code="GE001")])
        self.assertEqual(counts["graph_rules"], 1)
        self.assertEqual(counts["metadata_rules"], 1)
        self.assertEqual(counts["apex_rules"], 0)


class TypeScriptReportTest(unittest.TestCase):
    def test_optional_release_report(self):
        rules = [dict(category='lwc')]
        self.assertIsNone(lwc_ts_report('', '0.13.0', rules))
        rows = [dict(label=label, files=1, findings=2, speedup=speed,
                     samples=dict(aplint=[1, 2], eslint=[speed, 2 * speed]))
                for label, speed in [('projects', 4), ('fixtures', 30)]]
        report = dict(aplint='0.13.1', results=rows, rules=1,
                      projects=[dict(files=['card.ts'], findings=2)])
        with tempfile.TemporaryDirectory() as directory:
            path = Path(directory) / 'lwc-ts.json'
            def read():
                path.write_text(json.dumps(report))
                return lwc_ts_report(path, '0.13.1', rules)
            with self.assertRaises(FileNotFoundError):
                lwc_ts_report(path, '0.13.1', rules)
            self.assertEqual(read()['speedup'], 4)
            with self.assertRaises(ValueError):
                lwc_ts_report(path, '0.13.0', rules)
            with self.assertRaises(ValueError):
                lwc_ts_report(path, '0.13.1', rules * 2)
            for key, value in [('files', 3), ('findings', 0), ('speedup', 5),
                               ('samples', dict(aplint=[1, 0], eslint=[4, 8]))]:
                with self.subTest(key=key), self.assertRaises(ValueError):
                    original = rows[0][key]
                    rows[0][key] = value
                    read()
                rows[0][key] = original


class AuraReportTest(unittest.TestCase):
    def test_release_and_corpus(self):
        rules = [dict(category='aura', code='AU001'), dict(category='locker', code='AU002')]
        self.assertEqual(rule_counts(rules)['aura_rules'], 2)
        self.assertEqual(rule_counts(rules)['apex_rules'], 0)
        self.assertIsNone(aura_report('missing', 'old', []))
        rows = [dict(name=name, files=2, counts={'AU001': 1, 'AU002': 1}, findings=2,
                     samples=dict(aplint=[1, 2], eslint=[3, ms]))
                for name, ms in [('fixtures', 30), ('NPSP', 9)]]
        with tempfile.TemporaryDirectory() as directory:
            path = Path(directory) / 'aura.json'
            def read():
                path.write_text(json.dumps(dict(aplint='new', results=rows)))
                return aura_report(path, 'new', rules)
            self.assertEqual(read()['speedup'], 4)
            with self.assertRaises(ValueError):
                aura_report(path, 'old', rules)
            with self.assertRaises(ValueError):
                aura_report(path, 'new', rules[:1])
            rows[1]['samples']['aplint'][1] = 0
            with self.assertRaises(ValueError):
                read()


class LwcReportTest(unittest.TestCase):
    def test_optional_report_matches_catalog(self):
        rules = [dict(category='lwc'), dict(category='flow')]
        with tempfile.TemporaryDirectory() as directory:
            path = Path(directory) / 'lwc.json'
            self.assertIsNone(lwc_report(path, 'old', rules))
            report = dict(aplint='new', rules=1, projects=[dict(files=2)], speedup_geomean=3.5)
            path.write_text(json.dumps(report))
            self.assertEqual(lwc_report(path, 'new', rules), report)
            for version, catalog in [('old', rules), ('new', [])]:
                with self.assertRaises(ValueError):
                    lwc_report(path, version, catalog)
            report['projects'] = []
            path.write_text(json.dumps(report))
            with self.assertRaises(ValueError):
                lwc_report(path, 'new', rules)

class CPDTest(unittest.TestCase):
    def test_report(self):
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            self.assertIsNone(cpd_report(root, '1', '7'))
            (root / 'corpus.tsv').write_text('demo\towner/demo\tabc\n')
            path = root / 'cpd'
            path.mkdir()
            (path / 'summary.md').write_text('## Apex duplicate detection\n\nDemo')
            row = dict(project='demo', sha='abcd', pmdVersion='7',
                       seconds=dict(aplint=[1, 3], pmd=[6, 10]),
                       groups=dict(matched=1, aplint=2, pmd=3),
                       starts=dict(matched=6, aplint=6, pmd=6))
            report = dict(aplint='aplint 1', runs=2, minimumTokens=100, projects=[row])
            data = path / 'results.json'
            data.write_text(json.dumps(report))
            result = cpd_report(root, '1', '7')
            self.assertEqual(result['speedup'], 4)
            self.assertEqual(result['groups']['matched'], 1)
            self.assertEqual(result['starts']['matched'], 6)
            self.assertEqual(result['summary'], 'Demo')
            with self.assertRaises(ValueError):
                cpd_report(root, '2', '7')
            with self.assertRaises(ValueError):
                cpd_report(root, '1', '8')
            for change in [dict(sha='bad'), dict(seconds=dict(aplint=[1], pmd=[2, 2])),
                           dict(groups=dict(matched=5, aplint=4, pmd=5))]:
                data.write_text(json.dumps(dict(report, projects=[dict(row, **change)])))
                with self.assertRaises(ValueError):
                    cpd_report(root, '1', '7')
