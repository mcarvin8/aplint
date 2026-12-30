// Compare the native LWC rules against the pinned ESLint plugins.
// Run from the repository root after installing the audit dependencies.
const assert = require('node:assert/strict');
const { execFileSync } = require('node:child_process');
const fs = require('node:fs');
const { createRequire } = require('node:module');
const { tmpdir } = require('node:os');
const { dirname, join, resolve, relative, sep } = require('node:path');
const load = createRequire(join(__dirname, 'lwc/package.json'));
const { Linter } = load('eslint');
const babel = load('@babel/eslint-parser');
const { names, qualified, deprecated, typed } = require('./lwc/reference.cjs');
const linter = new Linter();
const binary = process.argv[2] || 'aplint';
const out = resolve(process.env.OUT || 'compare-out/lwc');
const root = fs.mkdtempSync(join(tmpdir(), 'aplint-lwc-'));
const expected = [];
const actual = [];
const counts = {};
const byName = new Map(Object.keys(names).map(code => [qualified(code), code]));

function run(...args) {
  return JSON.parse(execFileSync(binary, [...args, '--format', 'json']));
}

function checkFile(file, source, fixture) {
  const messages = linter.verify(source, file.endsWith('.ts') ? typed : {
    ...typed,
    languageOptions: {
      ecmaVersion: 2022, sourceType: 'module',
      parser: babel,
      parserOptions: {
        requireConfigFile: false,
        babelOptions: {
          babelrc: false, configFile: false,
          parserOpts: { plugins: ['decorators-legacy'] },
        },
      },
    },
  }, { reportUnusedDisableDirectives: false });
  const lines = source.split('\n');
  for (const m of messages) {
    assert(!m.fatal && byName.has(m.ruleId), file + ': ' + m.message);
    // ESLint columns count UTF-16 units, aplint columns count Unicode characters.
    const line = lines[m.line - 1];
    // LP009 sets a synthetic column of zero to bypass inline suppression.
    const column = Array.from(line.slice(0, Math.max(0, m.column - 1))).length + 1;
    expected.push([file, byName.get(m.ruleId), m.line, column, m.severity]);
  }
  if (fixture) assert(messages.some(m => m.ruleId === qualified(fixture)), file);
  const dest = join(root, file);
  fs.mkdirSync(dirname(dest), { recursive: true });
  fs.writeFileSync(dest, source);
}

// Subtract multisets so duplicate reports at the same location are significant.
function difference(rows, other) {
  const remaining = new Map();
  for (const row of other) {
    const key = JSON.stringify(row);
    remaining.set(key, (remaining.get(key) || 0) + 1);
  }
  return rows.filter(row => {
    const key = JSON.stringify(row);
    if (!remaining.get(key)) return true;
    remaining.set(key, remaining.get(key) - 1);
    return false;
  });
}

try {
  const catalog = run('rules', '--isolated').filter(r => r.category === 'lwc');
  assert.deepEqual(Object.fromEntries(catalog.map(r => [r.code, r.name])), names,
    'Update the LWC comparison when the rule catalog changes');
  for (const { code, aliases } of catalog) {
    assert(aliases.includes(qualified(code)), code + ' is missing its ESLint selector ' + qualified(code));
  }
  const fixtures = 'tests/fixtures/rules';
  for (const code of Object.keys(names)) {
    const file = code + '.js';
    checkFile('fixtures/lwc/example/' + file, fs.readFileSync(join(fixtures, file), 'utf8'), code);
  }
  counts.fixtures = catalog.length;
  const typedDir = 'tests/fixtures/lwc-ts';
  const modules = fs.readdirSync(typedDir).filter(file => file.endsWith('.ts')).sort();
  assert(modules.length);
  for (const file of modules) {
    checkFile('typescript/lwc/example/' + file, fs.readFileSync(join(typedDir, file), 'utf8'));
  }
  counts.typescript = modules.length;
  if (process.argv[3]) {
    const base = join(process.argv[3], 'force-app/main/default/lwc');
    const modules = fs.globSync('*/*.js', { cwd: base }).sort();
    assert(modules.length, 'No LWC Recipes modules found');
    counts.recipes = modules.length;
    for (const file of modules) {
      checkFile('recipes/lwc/' + file.split(sep).join('/'), fs.readFileSync(join(base, file), 'utf8'));
    }
  }
  const policy = join(root, 'aplint.toml');
  fs.writeFileSync(policy, '[rules.no-deprecated-module-import]\ndeprecated = ' + JSON.stringify(deprecated));
  for (const d of run('check', root, '--config', policy, '--select', 'lwc', '--exit-zero')) {
    assert.equal(d.rule, names[d.code]);
    const file = relative(root, d.path).split(sep).join('/');
    actual.push([file, d.code, d.line, d.column, { warning: 1, error: 2 }[d.severity]]);
  }
  const missing = difference(expected, actual);
  const extra = difference(actual, expected);
  const summary = ['## LWC parity against ESLint', '',
    catalog.length + ' shared rules verified by name and qualified ESLint selector.', '',
    '| Source | Files | ESLint | aplint | Missing | Extra |',
    '| --- | ---: | ---: | ---: | ---: | ---: |'];
  for (const [source, files] of Object.entries(counts)) {
    const totals = [expected, actual, missing, extra].map(rows =>
      rows.filter(([file]) => file.startsWith(source + '/')).length);
    summary.push('| ' + [source, files, ...totals].join(' | ') + ' |');
  }
  summary.push('', 'Compared file, rule, line, column and severity. See the artifact for exact rows.', '');
  fs.mkdirSync(out, { recursive: true });
  fs.writeFileSync(join(out, 'parity.json'), JSON.stringify({
    columns: ['file', 'rule', 'line', 'column', 'severity'], counts, missing, extra, expected, actual,
  }, null, 2));
  fs.writeFileSync(join(out, 'summary.md'), summary.join('\n'));
  console.log(summary.join('\n'));
  if (missing.length || extra.length) process.exitCode = 1;
} finally {
  fs.rmSync(root, { recursive: true, force: true });
}
