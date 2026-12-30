// Fresh CLI runs on pinned TypeScript sources, with no project scripts or configs.
const assert = require('node:assert/strict');
const fs = require('node:fs');
const { spawnSync, execFileSync } = require('node:child_process');
const { tmpdir } = require('node:os');
const { join, relative, resolve, sep } = require('node:path');
const { names, qualified, deprecated } = require('./lwc/reference.cjs');

const bin = resolve(process.env.APLINT || 'target/release/aplint');
const runs = Number(process.env.RUNS || 5);
assert(Number.isSafeInteger(runs) && runs >= 2);
const out = resolve(process.env.OUT || 'target/compare-lwc-ts-out');
const fixtures = resolve(process.env.FIXTURES || 'tests/fixtures/lwc-ts');
const aliases = new Map(Object.keys(names).map(code => [qualified(code), code]));
const catalog = JSON.parse(execFileSync(bin, ['rules', '--isolated', '--select', 'lwc', '--format', 'json']));
assert.equal(catalog.length, aliases.size);
for (const rule of catalog) assert(rule.aliases.includes(qualified(rule.code)), rule.code);
const portable = path => path.split(sep).join('/');
const mean = samples => samples.reduce((a, b) => a + b, 0) / samples.length;

function run(cwd, [cmd, ...args], timed = false) {
  const start = performance.now();
  const result = spawnSync(cmd, args, { cwd, maxBuffer: 64 * 1024 * 1024 });
  const elapsed = performance.now() - start;
  if (result.error) throw result.error;
  // ESLint exits 1 for error-level findings. aplint uses --exit-zero.
  assert(result.status === 0 || (cmd === process.execPath && result.status === 1),
    result.stderr.toString() || 'Unexpected exit ' + result.status);
  return timed ? elapsed : { rows: JSON.parse(result.stdout), log: result.stderr.toString() };
}

function compare(cwd, label, sources, projects = []) {
  assert(sources.length, label);
  for (const [file, original] of sources) {
    assert(fs.lstatSync(original).isFile(), original);
    const dest = join(cwd, file);
    fs.mkdirSync(join(dest, '..'), { recursive: true });
    fs.copyFileSync(original, dest);
  }
  fs.writeFileSync(join(cwd, 'aplint.toml'),
    '[rules.no-deprecated-module-import]\ndeprecated = ' + JSON.stringify(deprecated));
  const commands = {
    aplint: [bin, 'check', '.', '--config', 'aplint.toml', '--select', 'lwc', '--format', 'json', '--exit-zero'],
    eslint: [process.execPath, require.resolve('./lwc/node_modules/eslint/bin/eslint.js'), '--config',
      require.resolve('./lwc/typescript.config.cjs'), '--no-inline-config', '--format', 'json', '.'],
  };
  const native = run(cwd, [...commands.aplint, '--stats']);
  const stats = /Checked (\d+) files? with (\d+) rules?/.exec(native.log);
  assert(stats, native.log);
  assert.equal(Number(stats[1]), sources.length);
  assert.equal(Number(stats[2]), catalog.length);
  const actual = native.rows.map(d => [portable(relative(cwd, resolve(cwd, d.path))),
    d.code, d.line, d.column, d.severity]);
  const reference = run(cwd, commands.eslint).rows;
  assert.deepEqual(reference.map(f => portable(relative(cwd, f.filePath))).sort(),
    sources.map(([file]) => file).sort());
  const expected = reference.flatMap(f => {
    const lines = fs.readFileSync(f.filePath, 'utf8').split('\n');
    return f.messages.map(m => {
      assert(!m.fatal && aliases.has(m.ruleId), f.filePath + ': ' + m.message);
      const column = Array.from(lines[m.line - 1].slice(0, Math.max(0, m.column - 1))).length + 1;
      return [portable(relative(cwd, f.filePath)), aliases.get(m.ruleId), m.line, column,
        m.severity === 1 ? 'warning' : 'error'];
    });
  });
  fs.writeFileSync(join(out, label + '-parity.json'),
    JSON.stringify({ actual: actual.sort(), expected: expected.sort() }, null, 2));
  assert.deepEqual(actual, expected, label);
  for (const project of projects) {
    project.findings = actual.filter(([file]) => file.startsWith(project.name + '/')).length;
  }
  const samples = { aplint: [], eslint: [] };
  for (let i = 0; i < runs; i++) {
    const order = Object.keys(commands);
    if (i % 2) order.reverse();
    for (const tool of order) samples[tool].push(run(cwd, commands[tool], true));
  }
  return { label, files: sources.length, findings: actual.length, samples,
    speedup: mean(samples.eslint) / mean(samples.aplint) };
}

const root = fs.mkdtempSync(join(tmpdir(), 'aplint-ts-bench-'));
try {
  fs.mkdirSync(out, { recursive: true });
  const modules = [];
  const projects = [];
  for (const [name, folder, count] of [
    ['archive-viewer-connector', 'force-app/main/default/lwc', 2],
    ['lwc-ts', 'force-app/main/default/lwc', 1],
    ['lwc-upstream', 'packages/@lwc/integration-types/src/playground/modules/x', 5],
  ]) {
    const repo = resolve('target', name);
    const cwd = join(repo, folder);
    const revision = execFileSync('git', ['rev-parse', 'HEAD'], { cwd: repo, encoding: 'utf8' }).trim();
    const files = fs.globSync('*/*.ts', { cwd }).filter(f => !f.endsWith('.d.ts')).sort();
    assert.equal(files.length, count, name);
    projects.push({ name, revision, files: files.map(portable) });
    for (const file of files) modules.push([name + '/lwc/' + portable(file), join(cwd, file)]);
  }
  const checks = fs.globSync('*.ts', { cwd: fixtures }).sort()
    .map(file => ['lwc/example/' + file, join(fixtures, file)]);
  const results = [compare(join(root, 'fixtures'), 'fixtures', checks),
    compare(join(root, 'projects'), 'projects', modules, projects)];
  const summary = [
    '## LWC TypeScript',
    'All ' + catalog.length + ' Lightning rules explicitly enabled. Matched file, rule, line, column and severity.',
    'Mean of ' + runs + ' fresh processes per CLI after one parity run. Timings include startup and JSON output.', '',
    '| Corpus | Modules | Findings | aplint | ESLint | Speedup |',
    '|---|---:|---:|---:|---:|---:|',
    ...results.map(r => '| ' + [r.label, r.files, r.findings, mean(r.samples.aplint).toFixed(1) + ' ms',
      mean(r.samples.eslint).toFixed(1) + ' ms', r.speedup.toFixed(1) + 'x'].join(' | ') + ' |'), '',
    '| Project | Modules | Findings | Revision |',
    '|---|---:|---:|---|',
    ...projects.map(p => '| ' + [p.name, p.files.length, p.findings, p.revision].join(' | ') + ' |'), '',
  ].join('\n');
  console.log(summary);
  fs.writeFileSync(join(out, 'summary.md'), summary);
  const aplint = execFileSync(bin, ['--version'], { encoding: 'utf8' }).trim().split(' ').at(-1);
  fs.writeFileSync(join(out, 'lwc-ts.json'), JSON.stringify({ aplint, node: process.version,
    eslint: require('./lwc/node_modules/eslint/package.json').version,
    parser: require('./lwc/node_modules/@typescript-eslint/parser/package.json').version,
    rules: catalog.length, projects, results, summary }, null, 2));
} finally {
  fs.rmSync(root, { recursive: true, force: true });
}
