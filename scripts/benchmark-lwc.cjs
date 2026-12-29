// Node 24. See docs/benchmarks.md for setup and measurement scope.
const assert = require('node:assert/strict');
const { execFileSync, spawnSync } = require('node:child_process');
const fs = require('node:fs');
const { tmpdir } = require('node:os');
const { join, resolve, relative, sep } = require('node:path');

const env = process.env;
const runs = Number(env.RUNS || 5);
assert(Number.isSafeInteger(runs) && runs >= 2, 'RUNS must be an integer >= 2');
const bin = resolve(env.APLINT || 'target/release/aplint');
const out = resolve(env.OUT || 'target/compare-lwc-out');
const fixtures = resolve(env.FIXTURES || 'tests/fixtures/rules');
const engine = require(resolve(env.LWC_ENGINE || 'target/lwc-engine',
  'node_modules/@salesforce/code-analyzer-eslint-engine/package.json')).version;
const version = execFileSync(bin, ['--version'], { encoding: 'utf8' }).trim().split(' ').at(-1);
const catalog = JSON.parse(execFileSync(bin, ['rules', '--isolated', '--select', 'lwc', '--format', 'json']));
const selectors = new Map(catalog.map(r => [r.aliases.find(a => a.endsWith('/' + r.name)), r.code]));
assert(catalog.length && !selectors.has(undefined) && selectors.size === catalog.length, 'Invalid LWC aliases');
fs.mkdirSync(out, { recursive: true });
const inventory = join(out, 'selectors.json');
fs.writeFileSync(inventory, JSON.stringify([...selectors.keys()], null, 2));

function sample([cmd, ...args]) {
  const start = performance.now();
  execFileSync(cmd, args, { stdio: ['ignore', 'ignore', 'inherit'] });
  return performance.now() - start;
}

function memory([cmd, ...args]) {
  if (process.platform !== 'linux') return null;
  const rss = join(out, 'peak.rss');
  execFileSync('/usr/bin/time', ['-f', '%M', '-o', rss, cmd, ...args], { stdio: ['ignore', 'ignore', 'inherit'] });
  return Number(fs.readFileSync(rss, 'utf8').trim()) / 1024;
}

const mean = values => values.reduce((a, b) => a + b, 0) / values.length;
const portable = file => file.split(sep).join('/');

function compare(work, name, files, revision) {
  const root = join(work, name);
  for (const [file, source] of files) {
    const dest = join(root, file);
    fs.mkdirSync(join(dest, '..'), { recursive: true });
    fs.copyFileSync(source, dest);
  }
  const native = [bin, 'check', root, '--select', 'lwc', '--format', 'json', '--exit-zero'];
  const eslint = [process.execPath, require.resolve('./lwc-engine.cjs'), root, work, inventory];
  // LP005 has no deprecated modules by default. Keep project timings unconfigured.
  const verify = [...eslint.slice(1), 'verify'];
  const rule = '@lwc/lwc-platform/no-deprecated-module-import';
  if (!revision && selectors.has(rule)) {
    const deprecated = ['c/legacy'];
    const config = join(work, 'fixture.toml');
    fs.writeFileSync(config, '[rules.no-deprecated-module-import]\ndeprecated = ' + JSON.stringify(deprecated));
    native.push('--config', config);
    const eslintConfig = join(work, 'fixture.config.cjs');
    const rules = { [rule]: ['warn', { deprecated }] };
    fs.writeFileSync(eslintConfig, 'module.exports = ' + JSON.stringify([{ rules }]));
    verify.push(eslintConfig);
  } else {
    native.push('--isolated');
  }
  const options = { maxBuffer: 64 * 1024 * 1024 };
  const check = spawnSync(native[0], [...native.slice(1), '--stats'], { ...options, encoding: 'utf8' });
  assert.equal(check.status, 0, check.stderr || String(check.error));
  const stats = /Checked (\d+) files? with (\d+) rules?/.exec(check.stderr);
  assert(stats, check.stderr);
  assert.equal(Number(stats[1]), files.length, 'Unexpected aplint file count');
  assert.equal(Number(stats[2]), catalog.length, 'Unexpected aplint rule count');
  const found = JSON.parse(check.stdout);
  const ref = JSON.parse(execFileSync(eslint[0], verify, options));
  const path = file => portable(relative(root, file));
  assert.deepEqual(ref.filesToScan.map(path).sort(), files.map(([file]) => file).sort());
  const actual = found.map(d => [d.code, path(d.path), d.line, d.column]).sort();
  const expected = ref.violations.map(v => {
    const loc = v.codeLocations[v.primaryLocationIndex];
    const line = fs.readFileSync(loc.file, 'utf8').split('\n')[loc.startLine - 1];
    const column = Array.from(line.slice(0, loc.startColumn - 1)).length + 1;
    return [selectors.get(v.ruleName), path(loc.file), loc.startLine, column];
  }).sort();
  fs.writeFileSync(join(out, name + '.json'), JSON.stringify({ actual, expected }, null, 2));
  if (!revision) {
    const covered = new Set(found.map(d => d.code));
    const missing = catalog.map(r => r.code).filter(code => !covered.has(code));
    assert.deepEqual(missing, [], 'Missing positive fixtures: ' + missing.join(', '));
    // Salesforce's recommended preset opts into disallowUnderscoreUppercaseMix.
    const extra = expected.filter(([code, file, line]) => code === 'LW028' &&
      fs.readFileSync(join(root, file), 'utf8').split('\n')[line - 1].trim() === '@api name_withUpper;' &&
      !actual.some(row => row[0] === code && row[1] === file && row[2] === line));
    assert(extra.length <= 1);
    assert.deepEqual(actual, expected.filter(row => !extra.includes(row)), 'Unexpected fixture differences');
    return { matched: actual.length, eslint_only: extra.length };
  }
  assert.deepEqual(actual, expected, name + ' findings differ, see ' + out);

  // The untimed parity check warms both tools. Alternate order to reduce bias.
  const samples = [[], []];
  for (let i = 0; i < runs; i++) {
    for (const j of i % 2 ? [1, 0] : [0, 1]) samples[j].push(sample([native, eslint][j]));
  }
  return { name, revision, files: files.length, findings: found.length,
    aplint_ms: samples[0], eslint_ms: samples[1], speedup: mean(samples[1]) / mean(samples[0]),
    aplint_mib: memory(native), eslint_mib: memory(eslint) };
}

function project(work, name, dir) {
  const revision = execFileSync('git', ['-C', dir, 'rev-parse', 'HEAD'], { encoding: 'utf8' }).trim();
  const cwd = join(dir, 'force-app/main/default/lwc');
  const files = fs.globSync('*/*.js', { cwd }).sort().map(file => ['lwc/' + portable(file), join(cwd, file)]);
  assert(files.length, 'Empty project: ' + name);
  return compare(work, name, files, revision);
}

const work = fs.mkdtempSync(join(tmpdir(), 'aplint-lwc-bench-'));
try {
  const checks = catalog.map(({ code }) => ['lwc/example/' + code + '.js', join(fixtures, code + '.js')]);
  const fixture = compare(work, 'fixtures', checks);
  const projects = [
    project(work, 'lwc-recipes', env.RECIPES || 'target/lwc-recipes'),
    project(work, 'dreamhouse-lwc', env.DREAMHOUSE || 'target/lwc-dreamhouse'),
  ];
  const speedup = Math.exp(mean(projects.map(p => Math.log(p.speedup))));
  const mib = n => n == null ? '-' : n.toFixed(1);
  const summary = [
    '## LWC JavaScript',
    '',
    'aplint ' + version + ' vs code-analyzer-eslint-engine ' + engine + ' on Node ' + process.version +
      '. ' + catalog.length + ' shared rules. ' + fixture.matched + ' matching fixture findings outside timing.' +
      (selectors.has('@lwc/lwc-platform/no-deprecated-module-import') ?
        ' Only fixtures configure c/legacy as deprecated for LP005.' : '') +
      (fixture.eslint_only ? ' Code Analyzer alone flagged one LW028 name mixing uppercase and underscores.' : ''),
    '',
    'Mean of ' + runs + ' fresh processes after one warmup. Peak RSS measured separately on Linux.',
    '',
    '| Project | Revision | Files | Matched | aplint ms | ESLint ms | Speedup | aplint MiB | ESLint MiB |',
    '|---|---|---:|---:|---:|---:|---:|---:|---:|',
    ...projects.map(p => ['', p.name, p.revision.slice(0, 7), p.files, p.findings, mean(p.aplint_ms).toFixed(2),
      mean(p.eslint_ms).toFixed(2), p.speedup.toFixed(2) + 'x', mib(p.aplint_mib), mib(p.eslint_mib), ''].join('|')),
    '',
    'Geometric mean speedup across projects: ' + speedup.toFixed(2) + 'x.',
    '',
  ].join('\n');
  const result = { aplint: version, version: engine, node: process.version, rules: catalog.length,
    fixture, projects, speedup_geomean: speedup, summary };
  fs.writeFileSync(join(out, 'lwc.json'), JSON.stringify(result, null, 2));
  fs.writeFileSync(join(out, 'summary.md'), summary);
  console.log(summary);
} finally {
  fs.rmSync(work, { recursive: true, force: true });
}
