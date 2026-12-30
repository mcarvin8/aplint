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
const platform = load('@lwc/eslint-plugin-lwc-platform');

const lwc = load('@lwc/eslint-plugin-lwc');
const babel = load('@babel/eslint-parser');
const typescript = load('@typescript-eslint/parser');
const config = load('@salesforce/eslint-config-lwc/base')[0].rules;
const lightning = load('@salesforce/eslint-plugin-lightning');
const names = {
  LW002: 'newer-version-available',
  LW007: 'no-deprecated',
  LW003: 'no-api-reassignments',
  LW006: 'no-attributes-during-construction',
  LW005: 'no-async-operation',
  LW016: 'no-template-children',
  LW019: 'prefer-custom-event',
  LP007: 'no-dynamic-import-identifier',
  LP009: 'no-inline-disable',
  LP032: 'valid-dynamic-import-hint',
  LW008: 'no-disallowed-lwc-imports',
  LP004: 'no-create-context-provider',
  LP005: 'no-deprecated-module-import',
  LP027: 'no-lds-aura-controller-method',
  LP029: 'no-restricted-namespaces',
  LT004: 'valid-apex-method-invocation',
  LW017: 'no-unexpected-wire-adapter-usages',
  LW018: 'no-unknown-wire-adapters',
  LW029: 'valid-graphql-wire-adapter-callback-parameters',
  LW031: 'valid-wire',
  LW013: 'no-leading-uppercase-api-name',
  LW028: 'valid-api',
  LW030: 'valid-track',
  LP001: 'no-aura',
  LP028: 'no-process-env',
  LW009: 'no-document-query',
  LW012: 'no-inner-html',
  LP002: 'no-aura-libs',
  LP003: 'no-community-import',
  LP010: 'no-interop',
  LP011: 'no-interop-create',
  LP012: 'no-interop-dispatch',
  LP013: 'no-interop-execute',
  LP014: 'no-interop-execute-controller-with-client-def',
  LP015: 'no-interop-execute-privileged',
  LP016: 'no-interop-execute-raw-response',
  LP017: 'no-interop-execute-with-callback',
  LP018: 'no-interop-get-event',
  LP019: 'no-interop-get-module',
  LP020: 'no-interop-is-external-definition',
  LP021: 'no-interop-load-definitions',
  LP022: 'no-interop-module-instrumentation',
  LP023: 'no-interop-module-storage',
  LP024: 'no-interop-register',
  LP025: 'no-interop-render',
  LP026: 'no-interop-sanitize',
  LP030: 'no-site-import',
  LP031: 'no-wire-service',
};
const prefixes = { LW: '@lwc/lwc/', LP: '@lwc/lwc-platform/', LT: '@salesforce/lightning/' };
const qualified = code => prefixes[code.slice(0, 2)] + names[code];
const rules = Object.fromEntries(Object.keys(names).map(code => [qualified(code), code === 'LW012' ? 2 : 1]));
// LP005 is a project policy with no deprecated modules by default.
const deprecated = ['c/legacy'];
const configured = { ...rules, [qualified('LP005')]: [1, { deprecated }] };
for (const id of ['LW017', 'LW018']) {
  const key = qualified(id);
  configured[key] = [rules[key], config[key][1]];
}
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
  const messages = linter.verify(source, {
    languageOptions: {
      ecmaVersion: 2022, sourceType: 'module',
      parser: file.endsWith('.ts') ? typescript : babel,
      parserOptions: file.endsWith('.ts') ? { experimentalDecorators: true } : {
        requireConfigFile: false,
        babelOptions: {
          babelrc: false, configFile: false,
          parserOpts: { plugins: ['decorators-legacy'] },
        },
      },
    },
    plugins: { '@lwc/lwc-platform': platform, '@lwc/lwc': lwc, '@salesforce/lightning': lightning },
    rules: configured,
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
  const typed = 'tests/fixtures/lwc-ts';
  const modules = fs.readdirSync(typed).filter(file => file.endsWith('.ts')).sort();
  assert(modules.length);
  for (const file of modules) {
    checkFile('typescript/lwc/example/' + file, fs.readFileSync(join(typed, file), 'utf8'));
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
