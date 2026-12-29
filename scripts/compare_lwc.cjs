// Compare the native LWC import rules against the pinned standalone plugin.
// Run from the repository root after installing the audit dependencies.
const assert = require('node:assert/strict');
const { execFileSync } = require('node:child_process');
const fs = require('node:fs');
const { createRequire } = require('node:module');
const { tmpdir } = require('node:os');
const { join, resolve } = require('node:path');
const load = createRequire(resolve('target/lightning-audit/package.json'));
const { Linter } = load('eslint');
const platform = load('@lwc/eslint-plugin-lwc-platform');
assert.equal(Linter.version, '9.39.5');
assert.equal(load('@lwc/eslint-plugin-lwc-platform/package.json').version, '6.3.0');

const names = {
  LP002: 'no-aura-libs',
  LP003: 'no-community-import',
  LP030: 'no-site-import',
  LP031: 'no-wire-service',
};
const prefix = '@lwc/lwc-platform/';
const rules = Object.fromEntries(Object.values(names).map(name => [prefix + name, 'warn']));
const linter = new Linter();
const root = fs.mkdtempSync(join(tmpdir(), 'aplint-lwc-'));
try {
  const bundle = join(root, 'lwc', 'example');
  fs.mkdirSync(bundle, { recursive: true });
  const expected = [];
  for (const code of Object.keys(names)) {
    const file = code + '.js';
    const source = fs.readFileSync(join('tests/fixtures/rules', file), 'utf8');
    fs.writeFileSync(join(bundle, file), source);
    const messages = linter.verify(source, {
      languageOptions: { ecmaVersion: 2022, sourceType: 'module' },
      plugins: { '@lwc/lwc-platform': platform },
      rules,
    });
    assert(messages.some(m => m.ruleId === prefix + names[code]), file);
    for (const m of messages) {
      assert(!m.fatal, m.message);
      expected.push([file, m.ruleId, m.line, m.column, m.severity]);
    }
  }
  const rows = JSON.parse(execFileSync(process.argv[2] || 'aplint', [
    'check', root, '--isolated', '--select', 'lwc', '--format', 'json', '--exit-zero',
  ]));
  const actual = rows.map(d => {
    assert.equal(d.rule, names[d.code]);
    assert.equal(d.severity, 'warning');
    return [require('node:path').basename(d.path), prefix + d.rule, d.line, d.column, 1];
  });
  assert.deepEqual(actual.sort(), expected.sort());
  console.log('Matched', actual.length, 'findings across', Object.keys(names).length, 'LWC rules');
} finally {
  fs.rmSync(root, { recursive: true, force: true });
}
