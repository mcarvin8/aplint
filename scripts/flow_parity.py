"""Per-rule parity of aplint's flow rules with Code Analyzer's Flow Scanner.

usage: flow_parity.py <out dir> <corpus name>...

Reads, for each corpus, <name>.fs.json (Flow Scanner's report),
<name>.fs.log (its output), <name>.aplint.json, <name>.flows.txt,
<name>.hyperfine.json and the optional <name>.*.rss files written by
scripts/compare-flows.sh, and prints a Markdown summary.

Findings are compared as sets of (rule, file, line): Flow Scanner reports a
flow's findings again for each run that reaches it as a subflow. Flows that
Flow Scanner fails on (it reports nothing for them) are left out of both
sides and counted separately.

Known differences are explained rather than counted as mismatches:

- UnusedResource: Flow Scanner means to count {!merge fields} in
  <stringValue> and formula <expression> elements as uses, but a missing
  comma in its list of tags drops them. Its extra findings for resources
  referenced there are "explained".
- scripts/flow-parity-known.txt lists single findings that differ for a
  known reason, such as Flow Scanner results that change from run to run.
"""
import json
import os
import re
import sys
import xml.etree.ElementTree as ET

out, names = sys.argv[1], sys.argv[2:]
sys.stdout.reconfigure(encoding='utf-8')


def norm(p):
    return os.path.normcase(os.path.realpath(p))


def fs_findings(path):
    data = json.load(open(path, encoding='utf-8'))
    rows = set()
    for results in data.get('results', {}).values():
        for r in results:
            if r.get('flow'):
                last = r['flow'][-1]
                file, line = last.get('flow_path') or last.get('filename'), last.get('line_no')
            else:
                file, line = r.get('filename'), r.get('elem_line_no')
            if file:
                rows.add((r['query_id'], norm(file), line))
    return rows


def aplint_findings(path):
    return {(d['rule'], norm(d['path']), d['line'])
            for d in json.load(open(path, encoding='utf-8'))}


def crashed(log):
    text = open(log, encoding='utf-8', errors='replace').read()
    return {norm(m) for m in re.findall(r'error processing flow (.+?\.flow(?:-meta\.xml)?)', text)}


MERGE = re.compile(r'\{!([^}.]*)')


def local(tag):
    return tag.rsplit('}', 1)[-1]


def merge_field_uses(file):
    """Names referenced as {!name} in <stringValue> or <expression> text."""
    try:
        root = ET.parse(file).getroot()
    except (ET.ParseError, OSError):
        return set()
    used = set()
    for el in root.iter():
        if local(el.tag) in ('stringValue', 'expression') and el.text:
            used.update(m.strip() for m in MERGE.findall(el.text))
    return used


def element_name_at(file, line):
    """Name of the element whose start tag is on `line` (Flow Scanner's line)."""
    try:
        lines = open(file, encoding='utf-8').read().splitlines()
    except OSError:
        return None
    for text in lines[line - 1:line + 40]:
        m = re.search(r'<name>([^<]*)</name>', text)
        if m:
            return m.group(1)
    return None


def load_known():
    """(rule, repo-relative path, line) entries of flow-parity-known.txt."""
    path = os.path.join(os.path.dirname(os.path.abspath(__file__)), 'flow-parity-known.txt')
    known = set()
    for raw in open(path, encoding='utf-8'):
        # The path may contain spaces: the rule is the first field, the line the last.
        fields = raw.split('#', 1)[0].split()
        if len(fields) >= 3:
            rule, line = fields[0], int(fields[-1])
            path_ = raw.split('#', 1)[0].strip()[len(rule):].strip().rsplit(None, 1)[0]
            known.add((rule, path_.lower(), line))
    return known


KNOWN = load_known()


def explained(rule, file, line):
    path = file.replace(os.sep, '/').lower()
    if any(r == rule and n == line and path.endswith('/' + p) for r, p, n in KNOWN):
        return True
    if rule == 'UnusedResource':
        name = element_name_at(file, line)
        return name is not None and name in merge_field_uses(file)
    return False


def timing(result):
    """(mean, stddev) wall time in seconds from a hyperfine result, for both
    the 1.x export (`mean`, `stddev`) and the 2.x one (`measurements`)."""
    if 'mean' in result:
        return result['mean'], result.get('stddev') or 0.0
    values = [m['time_wall_clock']['value'] for m in result.get('measurements', [])
              if 'time_wall_clock' in m]
    if not values:
        return None
    mean = sum(values) / len(values)
    var = sum((v - mean) ** 2 for v in values) / (len(values) - 1) if len(values) > 1 else 0.0
    return mean, var ** 0.5


def fmt_time(t):
    if not t:
        return 'n/a'
    mean, sd = t
    if mean < 1:
        return f'{mean * 1000:.1f} ms ± {sd * 1000:.1f}'
    return f'{mean:.2f} s ± {sd:.2f}'


rules = [r['name'] for r in json.load(open(os.path.join(out, 'rules.json'))) if r['code'].startswith('AL7')]
version = open(os.path.join(out, 'engine-version.txt')).read().strip()
aplint_version = open(os.path.join(out, 'aplint-version.txt')).read().strip()

print('# aplint vs Code Analyzer Flow Scanner\n')
print(f'{aplint_version}, code-analyzer-flow-engine {version} (Flow Scanner run directly with '
      f'`python -m flow_scanner`, without the `sf` CLI).\n')

print('## Speed\n')
print('| Corpus | Flows | aplint | Flow Scanner | Speedup | aplint max RSS | Flow Scanner max RSS |')
print('|---|---:|---:|---:|---:|---:|---:|')
totals = {}
for name in names:
    count = open(os.path.join(out, f'{name}.count')).read().strip()
    results = json.load(open(os.path.join(out, f'{name}.hyperfine.json')))['results']
    runs = {r.get('name') or r['command']: timing(r) for r in results}
    a, f = runs.get('aplint'), runs.get('flow-scanner')
    speedup = f'{f[0] / a[0]:.0f}×' if a and f and a[0] else 'n/a'

    def rss(tool):
        p = os.path.join(out, f'{name}.{tool}.rss')
        if not os.path.exists(p):
            return 'n/a'
        # GNU time may write "Command exited with non-zero status N" first.
        lines = [l for l in open(p).read().splitlines() if l.strip().isdigit()]
        return f'{int(lines[-1]) / 1024:.0f} MB' if lines else 'n/a'

    print(f'| {name} | {count} | {fmt_time(a)} | {fmt_time(f)} | {speedup} '
          f'| {rss("aplint")} | {rss("fs")} |')

print('\n## Parity\n')
print('Findings on the same file and line, by rule. "Explained" are findings that differ for a '
      'documented reason (see `scripts/flow_parity.py` and `scripts/flow-parity-known.txt`).\n')
fs_all, al_all, crashes, flows = set(), set(), set(), set()
for name in names:
    flows |= {norm(l.strip()) for l in open(os.path.join(out, f'{name}.flows.txt'), encoding='utf-8') if l.strip()}
    crashes |= crashed(os.path.join(out, f'{name}.fs.log'))
    fs_all |= fs_findings(os.path.join(out, f'{name}.fs.json'))
    al_all |= aplint_findings(os.path.join(out, f'{name}.aplint.json'))
keep = flows - crashes
fs_all = {k for k in fs_all if k[1] in keep}
al_all = {k for k in al_all if k[1] in keep}

print('| Rule | Flow Scanner | aplint | Both | Only Flow Scanner | Only aplint | Explained |')
print('|---|---:|---:|---:|---:|---:|---:|')
mismatches = []
for rule in rules:
    f = {k for k in fs_all if k[0] == rule}
    a = {k for k in al_all if k[0] == rule}
    only_f, only_a = f - a, a - f
    ok = {k for k in only_f | only_a if explained(*k)}
    print(f'| {rule} | {len(f)} | {len(a)} | {len(f & a)} | {len(only_f - ok)} | {len(only_a - ok)} '
          f'| {len(ok)} |')
    mismatches += [('Flow Scanner', k) for k in sorted(only_f - ok)]
    mismatches += [('aplint', k) for k in sorted(only_a - ok)]

print(f'\n{len(keep)} flows compared; Flow Scanner failed on {len(crashes & flows)} '
      'and reported nothing for them, so they are left out.\n')
if mismatches:
    print('<details><summary>Unexplained differences (first 100)</summary>\n')
    for tool, (rule, file, line) in mismatches[:100]:
        print(f'- only {tool}: {rule} `{file}:{line}`')
    print('\n</details>')
else:
    print('No unexplained differences.')
