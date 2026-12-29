// Compare the native LWC rules against the pinned ESLint plugins.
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

const lwc = load('@lwc/eslint-plugin-lwc');
assert.equal(load('@lwc/eslint-plugin-lwc/package.json').version, '3.5.0');
const babel = load('@babel/eslint-parser');
assert.equal(load('@babel/eslint-parser/package.json').version, '7.27.5');
const config = load('@salesforce/eslint-config-lwc/base')[0].rules;
assert.equal(load('@salesforce/eslint-config-lwc/package.json').version, '4.1.2');
const lightning = load('@salesforce/eslint-plugin-lightning');
assert.equal(load('@salesforce/eslint-plugin-lightning/package.json').version, '2.0.0');
const names = {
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
const configured = { ...rules };
for (const id of ['LW017', 'LW018']) {
  const key = qualified(id);
  configured[key] = [rules[key], config[key][1]];
}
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
      plugins: { '@lwc/lwc-platform': platform, '@lwc/lwc': lwc, '@salesforce/lightning': lightning },
      rules: configured,
    });
    for (const m of messages) assert(!m.fatal, m.message);
    assert(messages.some(m => m.ruleId === qualified(code)), file);
    for (const m of messages) {
      expected.push([file, m.ruleId, m.line, m.column, m.severity]);
    }
  }
  const rows = JSON.parse(execFileSync(process.argv[2] || 'aplint', [
    'check', root, '--isolated', '--select', 'lwc', '--format', 'json', '--exit-zero',
  ]));
  const actual = rows.map(d => {
    assert.equal(d.rule, names[d.code]);
    assert.equal(d.severity, rules[qualified(d.code)] === 2 ? 'error' : 'warning');
    return [require('node:path').basename(d.path), qualified(d.code), d.line, d.column, rules[qualified(d.code)]];
  });
  assert.deepEqual(actual.sort(), expected.sort());
  console.log('Matched', actual.length, 'findings across', Object.keys(names).length, 'LWC rules');
} finally {
  fs.rmSync(root, { recursive: true, force: true });
}
