const platform = require('@lwc/eslint-plugin-lwc-platform');

const lwc = require('@lwc/eslint-plugin-lwc');
const typescript = require('@typescript-eslint/parser');
const config = require('@salesforce/eslint-config-lwc/base')[0].rules;
const lightning = require('@salesforce/eslint-plugin-lightning');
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
const plugins = { '@lwc/lwc-platform': platform, '@lwc/lwc': lwc, '@salesforce/lightning': lightning };
const typed = {
  languageOptions: {
    ecmaVersion: 2022, sourceType: 'module', parser: typescript,
    parserOptions: { experimentalDecorators: true },
  },
  plugins,
  rules: configured,
};
module.exports = { names, qualified, deprecated, typed };
