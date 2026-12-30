// Run from the repo root with Node 24. Both tools read the same staged scripts.
const assert = require('node:assert/strict');
const fs = require('node:fs');
const { execFileSync } = require('node:child_process');
const { join, resolve, relative, sep } = require('node:path');
const { tmpdir } = require('node:os');

const bin = resolve(process.env.APLINT || 'target/release/aplint');
const out = resolve(process.env.OUT || 'target/compare-aura-out');
const corpus = resolve(process.env.NPSP || 'target/aura-npsp');
const runs = Number(process.env.RUNS || 5);
assert(Number.isSafeInteger(runs) && runs >= 2);
const catalog = JSON.parse(execFileSync(bin, ['rules', '--isolated', '--select', 'aura,locker', '--format', 'json']));
const aliases = new Map(catalog.map(r => [r.aliases[0], r.code]));
assert.equal(aliases.size, 8);
fs.mkdirSync(out, { recursive: true });

function compare(work, name, files) {
  const cwd = join(work, name);
  assert(files.length, 'Empty corpus: ' + name);
  for (const [file, source] of files) {
    const dest = join(cwd, file);
    fs.mkdirSync(join(dest, '..'), { recursive: true });
    fs.copyFileSync(source, dest);
  }
  const commands = {
    aplint: [bin, 'check', 'aura', '--isolated', '--select', 'aura,locker', '--format', 'json', '--exit-zero'],
    eslint: [process.execPath, require.resolve('./node_modules/eslint/bin/eslint.js'),
      '--no-inline-config', '--config', join(__dirname, 'eslint.config.cjs'), '--format', 'json', 'aura'],
  };
  function run([cmd, ...args], timed = false) {
    const start = performance.now();
    const data = execFileSync(cmd, args, { cwd, maxBuffer: 64 * 1024 * 1024 });
    return timed ? performance.now() - start : JSON.parse(data);
  }
  const native = run(commands.aplint).map(d =>
    [d.path.split(sep).join('/'), d.code, d.line, d.column, d.severity]);
  const results = run(commands.eslint);
  assert.equal(results.length, files.length);
  const reference = results.flatMap(f => f.messages.map(m => {
    assert(aliases.has(m.ruleId), m.message);
    return [relative(cwd, f.filePath).split(sep).join('/'),
      aliases.get(m.ruleId), m.line, m.column, m.severity === 1 ? 'warning' : 'error'];
  }));
  for (const [tool, rows] of Object.entries({ aplint: native, eslint: reference })) {
    fs.writeFileSync(join(out, name + '-' + tool + '.json'), JSON.stringify(rows.sort(), null, 2));
  }
  console.log(name, files.length, native.length, reference.length);
  assert.deepEqual(native, reference);
  if (name === 'fixtures') {
    assert.equal(new Set(native.map(row => row[1])).size, 8);
  }
  const samples = { aplint: [], eslint: [] };
  for (let i = 0; i < runs; i++) {
    const order = Object.keys(commands);
    if (i % 2) order.reverse();
    for (const tool of order) samples[tool].push(run(commands[tool], true));
  }
  const counts = Object.fromEntries(catalog.map(({ code }) =>
    [code, native.filter(row => row[1] === code).length]));
  return { name, files: files.length, findings: native.length, counts, samples };
}

const work = fs.mkdtempSync(join(tmpdir(), 'aplint-aura-'));
try {
  const fixtures = catalog.map(({ code }) => ['aura/' + code + '/' + code + 'Controller.js',
    resolve(process.env.FIXTURES || 'tests/fixtures/rules', code + '.js')]);
  const root = join(corpus, 'force-app/main/default');
  const files = fs.globSync('aura/*/*.js', { cwd: root }).sort()
    .map(file => [file.split(sep).join('/'), join(root, file)])
    .filter(([file]) => /^aura\/([^/]+)\/\1(Controller|Helper|Renderer)\.js$/.test(file));
  const results = [compare(work, 'fixtures', fixtures), compare(work, 'NPSP', files)];
  const revision = execFileSync('git', ['rev-parse', 'HEAD'], { cwd: corpus, encoding: 'utf8' }).trim();
  const mean = a => a.reduce((x, y) => x + y, 0) / a.length;
  const aplint = execFileSync(bin, ['--version'], { encoding: 'utf8' }).trim().split(' ').at(-1);
  const version = require('./node_modules/@salesforce/eslint-plugin-aura/package.json').version;
  const summary = [
    '## Aura JavaScript including Lightning Locker',
    'All eight rules matched by file, code, line, column and severity.',
    'Mean elapsed time over ' + runs + ' fresh CLI processes after one parity run per tool.',
    'NPSP revision ' + revision, '',
    '| Corpus | Scripts | Findings | aplint | Salesforce Aura ESLint plugin | Speedup |',
    '|---|---:|---:|---:|---:|---:|',
    ...results.map(({ name, files, findings, samples }) => {
      const a = mean(samples.aplint), e = mean(samples.eslint);
      return '| ' + [name, files, findings, a.toFixed(1) + ' ms', e.toFixed(1) + ' ms',
        (e / a).toFixed(1) + 'x'].join(' | ') + ' |';
    }), '',
    '| Rule | ' + results.map(r => r.name).join(' | ') + ' |',
    '|---|---:|---:|',
    ...catalog.map(({ code, aliases }) => '| ' + code + ' ' + aliases[0] + ' | ' +
      results.map(r => r.counts[code]).join(' | ') + ' |'), '',
  ].join('\n');
  console.log(summary);
  fs.writeFileSync(join(out, 'summary.md'), summary);
  fs.writeFileSync(join(out, 'aura.json'), JSON.stringify({
    aplint, version, node: process.version, revision, results, summary,
  }, null, 2));
} finally {
  fs.rmSync(work, { recursive: true, force: true });
}
