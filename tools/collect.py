"""Turn one run of aplint's comparison scripts into a result for the page.

usage: python3 tools/collect.py <pmd-out> <flows-out> <results-dir> <run-url> [regex-out]

<pmd-out> and <flows-out> are the output folders of scripts/compare.sh and
scripts/compare-flows.sh (in the aplint repository at the release tag).
Writes <results-dir>/<date>-<aplint version>.json and adds it to
<results-dir>/index.json, which lists every result, oldest first, and copies
the release's rule list (`aplint rules --format json`) to
<results-dir>/rules.json for the rules page.

Env: APPEXCHANGE_OUT (AppExchange comparison artifact for supported releases),
RUNNER_LABEL (the machine, for the page), RESULT_DATE (an ISO time to
use instead of now, to redo a past run from its artifacts).
"""
import datetime
import json
import math
import os
import platform
import re
import sys
from statistics import geometric_mean, mean


def read(path, default=''):
    try:
        with open(path, encoding='utf-8') as f:
            return f.read().strip()
    except OSError:
        return default


def timing(result):
    """(mean, stddev) in seconds from a hyperfine result (1.x or 2.x export)."""
    if 'mean' in result:
        return result['mean'], result.get('stddev') or 0.0
    values = [m['time_wall_clock']['value'] for m in result.get('measurements', [])
              if 'time_wall_clock' in m]
    if not values:
        return None
    mean = sum(values) / len(values)
    var = sum((v - mean) ** 2 for v in values) / (len(values) - 1) if len(values) > 1 else 0.0
    return mean, var ** 0.5


def rss(path):
    """Max RSS in MiB from a GNU time %M file (KiB), or None. The value is
    the last line: a non-zero exit adds a status line before it."""
    text = read(path).splitlines()[-1:] or ['']
    text = text[0].strip()
    return round(int(text) / 1024, 1) if text.isdigit() else None


def tables(md):
    """Every Markdown table in `md` as a list of {header: cell} rows."""
    out, rows, head = [], None, None
    for line in md.splitlines() + ['']:
        if line.startswith('|'):
            cells = [c.strip() for c in line.strip().strip('|').split('|')]
            if head is None:
                head = cells
            elif not all(set(c) <= set('-:') for c in cells):
                rows.append(dict(zip(head, cells)))
            if rows is None:
                rows = []
        elif head is not None:
            out.append(rows or [])
            rows, head = None, None
    return out


def num(cell):
    m = re.match(r'-?\d+(\.\d+)?', cell.replace(',', ''))
    return float(m.group()) if m else 0.0


def agreement(md, matched, only):
    """Matched / (matched + only one tool), over every rule row of the
    parity table (the one with a `matched` column)."""
    for rows in tables(md):
        if rows and matched in rows[0]:
            m = sum(num(r[matched]) for r in rows)
            o = sum(num(r[c]) for r in rows for c in only)
            return {'matched': int(m), 'differ': int(o),
                    'pct': round(100 * m / (m + o), 2) if m + o else None}
    return None


def per_rule(md, key, matched, only):
    """{rule (code or name): {matched, differ, pct}} from the parity table."""
    for rows in tables(md):
        if rows and matched in rows[0] and key in rows[0]:
            out = {}
            for r in rows:
                m, o = num(r[matched]), sum(num(r[c]) for c in only)
                out[r[key]] = {'matched': int(m), 'differ': int(o),
                               'pct': round(100 * m / (m + o), 2) if m + o else None}
            return out
    return {}


def side(out, other, other_key, generated=('subflow-cycles',)):
    projects = []
    for line in read(os.path.join(out, 'corpus.tsv')).splitlines():
        name, repo, sha = (line.split('\t') + ['', ''])[:3]
        hf = os.path.join(out, f'{name}.hyperfine.json')
        if not os.path.exists(hf):
            continue
        with open(hf, encoding='utf-8') as f:
            res = {r.get('name') or r.get('command'): timing(r) for r in json.load(f)['results']}
        a, o = res.get('aplint'), res.get(other)
        projects.append({
            'name': name, 'repo': repo, 'sha': sha, 'generated': name in generated,
            'aplint': a, other_key: o,
            'speedup': round(o[0] / a[0], 2) if a and o and a[0] else None,
            'aplint_rss': rss(os.path.join(out, f'{name}.aplint.rss')),
            f'{other_key}_rss': rss(os.path.join(out, f'{name}.{"pmd" if other == "pmd" else "fs"}.rss')),
        })
    real = [p['speedup'] for p in projects if p['speedup'] and not p['generated']]
    geo = round(math.exp(sum(map(math.log, real)) / len(real)), 2) if real else None
    return {'projects': projects, 'speedup_geomean': geo,
            'summary': read(os.path.join(out, 'summary.md'))}


def regex_report(flows, directory=None):
    """Support both the combined Code Analyzer artifact and a separate report."""
    flow, marker, rest = flows['summary'].partition('## aplint vs Salesforce Regex')
    flows['summary'] = flow.rstrip()
    summary = read(os.path.join(directory, 'summary.md')) if directory else (marker + rest).strip()
    if not summary:
        return None
    version = re.search(r'code-analyzer-regex-engine (\S+)', summary)
    speed = re.search(r'Geometric mean speedup across projects is (\d+(?:\.\d+)?)', summary)
    parity = agreement(summary, 'Both tools', ['Only Regex', 'Only aplint'])
    if not (version and speed and parity):
        raise ValueError('Incomplete Salesforce Regex benchmark report')
    return {'version': version[1], 'speedup_geomean': float(speed[1]),
            'agreement': parity, 'summary': summary}


def appexchange_report(directory, rules, version):
    """Compute exact agreement from raw project counts, excluding fixture results."""
    codes = {r['name']: r['code'] for r in rules if r['category'] == 'appexchange'}
    if not codes:
        return None, {}
    if not directory:
        raise ValueError('Missing AppExchange artifact')
    with open(os.path.join(directory, 'results.json'), encoding='utf-8') as f:
        data = json.load(f)
    summary = read(os.path.join(directory, 'summary.md'))
    projects = data['projects']
    if (not summary or not projects or data['aplint'].split()[-1] != version
            or set(data['fixtures']['matched']) != codes.keys()):
        raise ValueError('Incomplete or mismatched AppExchange report')

    def stats(matched, differ):
        total = matched + differ
        return dict(matched=matched, differ=differ,
                    pct=round(100 * matched / total, 2) if total else None)

    counts = {}
    for name, code in codes.items():
        matched = sum(p['matched'].get(name, 0) for p in projects)
        differ = sum(p[key].get(name, 0) for p in projects for key in ('onlyPMD', 'onlyAplint'))
        counts[code] = stats(matched, differ)
    overall = stats(sum(c['matched'] for c in counts.values()), sum(c['differ'] for c in counts.values()))
    ratios = [sum(p['seconds']['pmd']) / sum(p['seconds']['aplint']) for p in projects]
    speed = round(math.exp(sum(map(math.log, ratios)) / len(ratios)), 2)
    return dict(version=data['engine'], pmd_version=data['fixtures']['pmdVersion'],
                projects=projects, summary=summary, speedup_geomean=speed, agreement=overall), counts


def lwc_report(path, version, rules):
    """Only attach measurements for the catalog published in this run."""
    if not path or not os.path.isfile(path):
        return None
    with open(path, encoding='utf-8') as f:
        report = json.load(f)
    if report['aplint'] != version or report['rules'] != rule_counts(rules)['lwc_rules']:
        raise ValueError('LWC benchmark does not match the release catalog')
    if not report['projects'] or not math.isfinite(report['speedup_geomean']) or report['speedup_geomean'] <= 0:
        raise ValueError('Invalid LWC performance data')
    return report


def lwc_ts_report(path, version, rules):
    """Publish the combined upstream timing separately from fixture measurements."""
    if not path:
        return None
    with open(path, encoding='utf-8') as f:
        report = json.load(f)
    if report['aplint'] != version or report['rules'] != rule_counts(rules)['lwc_rules']:
        raise ValueError('TypeScript benchmark does not match the release catalog')
    rows = report['results']
    if sorted(row['label'] for row in rows) != ['fixtures', 'projects']:
        raise ValueError('Unexpected TypeScript corpus')
    for row in rows:
        native, eslint = row['samples']['aplint'], row['samples']['eslint']
        if (row['files'] <= 0 or row['findings'] < 0 or len(native) < 2
                or len(native) != len(eslint)
                or any(not math.isfinite(t) or t <= 0 for t in native + eslint)):
            raise ValueError('Invalid TypeScript measurements')
        speedup = sum(eslint) / sum(native)
        if not math.isclose(speedup, row['speedup']):
            raise ValueError('Inconsistent TypeScript speedup')
        if row['label'] == 'projects':
            projects = report['projects']
            if (sum(len(p['files']) for p in projects) != row['files']
                    or sum(p['findings'] for p in projects) != row['findings']):
                raise ValueError('Inconsistent TypeScript project totals')
            report['speedup'] = speedup
    return report


def aura_report(path, version, rules):
    """Use the real project for the speedup, keeping fixtures separate."""
    codes = {r['code'] for r in rules if r['category'] in ('aura', 'locker')}
    if not path or not codes:
        return None
    with open(path, encoding='utf-8') as f:
        report = json.load(f)
    rows = report['results']
    if report['aplint'] != version or sorted(r['name'] for r in rows) != ['NPSP', 'fixtures']:
        raise ValueError('Unexpected Aura release or corpus')
    for row in rows:
        counts = row['counts']
        if set(counts) != codes or sum(counts.values()) != row['findings'] or row['files'] <= 0:
            raise ValueError('Aura benchmark does not match the release catalog')
        if row['name'] == 'fixtures' and min(counts.values()) < 1:
            raise ValueError('Incomplete Aura fixture coverage')
        native, eslint = row['samples']['aplint'], row['samples']['eslint']
        if (len(native) < 2 or len(native) != len(eslint)
                or any(not math.isfinite(t) or t <= 0 for t in native + eslint)):
            raise ValueError('Invalid Aura timings')
        if row['name'] == 'NPSP':
            report['speedup'] = sum(eslint) / sum(native)
    return report


def rule_counts(rules):
    """Count built-ins from the release catalog, independent of benchmark findings."""
    counts = dict(apex_rules=0, flow_rules=0, regex_rules=0, appexchange_rules=0, lwc_rules=0, aura_rules=0, metadata_rules=0, graph_rules=0)
    for rule in rules:
        category = rule['category']
        if category == 'locker':
            category = 'aura'
        key = category + '_rules' if category in ('flow', 'regex', 'appexchange', 'lwc', 'aura', 'metadata', 'graph') else 'apex_rules'
        counts[key] += 1
    return counts


def rule_catalog(version, rules, pmd_out, results):
    """Join the optional release export by code. Older releases have no fix metadata."""
    catalog = {'aplint': version, 'rules': rules}
    export = os.path.join(pmd_out, 'fixable.json')
    previous = os.path.join(results, 'rules.json')
    if os.path.isfile(export):
        with open(export, encoding='utf-8') as f:
            codes = [rule['code'] for rule in json.load(f)]
    elif os.path.isfile(previous):
        # A run started before the export step was added can still publish this release.
        with open(previous, encoding='utf-8') as f:
            old = json.load(f)
        codes = old.get('fixable') if old['aplint'] == version else None
    else:
        codes = None
    if codes is not None:
        known = {rule['code'] for rule in rules}
        if not set(codes) <= known:
            raise ValueError('fixable rule missing from release catalog')
        catalog['fixable'] = sorted(set(codes))
    return catalog


def cpd_report(pmd_out, version, pmd_version):
    directory = os.path.join(pmd_out, 'cpd')
    if not os.path.isdir(directory):
        return None
    with open(os.path.join(directory, 'results.json'), encoding='utf-8') as f:
        report = json.load(f)
    rows = report['projects']
    summary = read(os.path.join(directory, 'summary.md'))
    if (report['aplint'] != f'aplint {version}' or report['minimumTokens'] != 100
            or report['runs'] < 2 or not rows or not summary.startswith('## Apex duplicate detection')):
        raise ValueError('Invalid CPD report or release')
    revisions = {name: sha for name, _, sha in
                 (line.split('\t') for line in read(os.path.join(pmd_out, 'corpus.tsv')).splitlines())}
    if len(rows) != len(revisions) or {r['project'] for r in rows} != revisions.keys():
        raise ValueError('CPD corpus differs from the PMD benchmark')
    ratios = []
    for row in rows:
        if row['pmdVersion'] != pmd_version or not row['sha'].startswith(revisions[row['project']]):
            raise ValueError('CPD used a different PMD version or project revision')
        samples = row['seconds']
        for tool in ('aplint', 'pmd'):
            if len(samples[tool]) != report['runs'] or not all(
                    math.isfinite(t) and t > 0 for t in samples[tool]):
                raise ValueError('Invalid CPD timings')
        ratios.append(mean(samples['pmd']) / mean(samples['aplint']))
        for metric in ('groups', 'starts'):
            counts = row[metric]
            if not 0 <= counts['matched'] <= min(counts['aplint'], counts['pmd']):
                raise ValueError('Invalid CPD agreement')
    return dict(speedup=geometric_mean(ratios), summary=summary.split('\n', 1)[1].strip(),
                **{metric: {k: sum(row[metric][k] for row in rows)
                            for k in ('aplint', 'pmd', 'matched')} for metric in ('groups', 'starts')})


def main():
    pmd_out, flows_out, results, run_url = sys.argv[1:5]
    version = read(os.path.join(pmd_out, 'aplint-version.txt')).split()[-1]
    now = datetime.datetime.now(datetime.timezone.utc)
    if os.environ.get('RESULT_DATE'):
        now = datetime.datetime.fromisoformat(os.environ['RESULT_DATE'].replace('Z', '+00:00'))
    with open(os.path.join(pmd_out, 'rules.json'), encoding='utf-8') as f:
        rules = json.load(f)
    catalog = rule_catalog(version, rules, pmd_out, results)
    by_name = {r['name']: r['code'] for r in rules}
    pmd = side(pmd_out, 'pmd', 'pmd')
    pmd['agreement'] = agreement(pmd['summary'], 'Matched', ['Only PMD', 'Only aplint'])
    flows = side(flows_out, 'flow-scanner', 'flow_scanner')
    regex = regex_report(flows, sys.argv[5] if len(sys.argv) > 5 else None)
    flows['agreement'] = agreement(flows['summary'], 'Both', ['Only Flow Scanner', 'Only aplint'])
    # Agreement per rule code, for the rules page.
    rule_agreement = per_rule(pmd['summary'], 'Code', 'Matched', ['Only PMD', 'Only aplint'])
    for name, a in per_rule(flows['summary'], 'Rule', 'Both',
                            ['Only Flow Scanner', 'Only aplint']).items():
        if name in by_name:
            rule_agreement[by_name[name]] = a
    if regex:
        for rule, stats in per_rule(regex['summary'], 'Rule', 'Both tools',
                                    ['Only Regex', 'Only aplint']).items():
            if rule in by_name:
                rule_agreement[by_name[rule]] = stats
    ax, ax_counts = appexchange_report(os.environ.get('APPEXCHANGE_OUT'), rules, version)
    rule_agreement.update(ax_counts)
    result = {
        'date': now.strftime('%Y-%m-%dT%H:%M:%SZ'),
        'aplint': version,
        'pmd_version': read(os.path.join(pmd_out, 'pmd-version.txt')),
        'engine_version': read(os.path.join(flows_out, 'engine-version.txt')),
        'python': read(os.path.join(flows_out, 'python-version.txt')),
        'runner': os.environ.get('RUNNER_LABEL') or f'{platform.system()} {platform.machine()}',
        'run_url': run_url,
        'pmd': pmd,
        'flows': flows,
        'rules': rule_agreement,
    }
    cpd = cpd_report(pmd_out, version, result['pmd_version'])
    if cpd:
        result['cpd'] = cpd
    typed = lwc_ts_report(os.environ.get('LWC_TS_REPORT'), version, rules)
    if typed:
        result['lwc_ts'] = typed
    aura = aura_report(os.environ.get('AURA_REPORT'), version, rules)
    if aura:
        result['aura'] = aura
    lwc = lwc_report(os.environ.get('LWC_REPORT'), version, rules)
    if lwc:
        result['lwc'] = lwc
    if ax:
        result['appexchange'] = ax
    if regex:
        result['regex'] = regex
    os.makedirs(results, exist_ok=True)
    name = f'{now:%Y-%m-%d}-v{version}.json'
    with open(os.path.join(results, name), 'w', encoding='utf-8', newline='\n') as f:
        json.dump(result, f, indent=1)
        f.write('\n')
    index_path = os.path.join(results, 'index.json')
    try:
        with open(index_path, encoding='utf-8') as f:
            index = json.load(f)
    except OSError:
        index = []
    # A second run on the same day and version replaces the first.
    index = [e for e in index if e['file'] != name] + [{
        'file': name, 'date': result['date'], 'aplint': version,
        'pmd_version': result['pmd_version'], 'engine_version': result['engine_version'],
        'pmd_speedup': pmd['speedup_geomean'], 'flows_speedup': flows['speedup_geomean'],
        'pmd_agreement': (pmd['agreement'] or {}).get('pct'),
        'flows_agreement': (flows['agreement'] or {}).get('pct'),
        **rule_counts(rules),
    }]
    if cpd:
        index[-1]['cpd_speedup'] = cpd['speedup']
    if typed:
        index[-1]['lwc_ts_speedup'] = typed['speedup']
    if aura:
        index[-1].update(aura_version=aura['version'], aura_speedup=aura['speedup'])
    if lwc:
        index[-1].update(lwc_version=lwc['version'], lwc_speedup=lwc['speedup_geomean'])
    if regex:
        index[-1].update(regex_version=regex['version'], regex_speedup=regex['speedup_geomean'],
                         regex_agreement=regex['agreement']['pct'])
    if ax:
        index[-1].update(appexchange_version=ax['version'],
                         appexchange_speedup=ax['speedup_geomean'], appexchange_agreement=ax['agreement']['pct'])
    index.sort(key=lambda e: e['date'])
    with open(index_path, 'w', encoding='utf-8', newline='\n') as f:
        json.dump(index, f, indent=1)
        f.write('\n')
    with open(os.path.join(results, 'rules.json'), 'w', encoding='utf-8', newline='\n') as f:
        json.dump(catalog, f, indent=1)
        f.write('\n')
    print(name)


if __name__ == '__main__':
    main()
