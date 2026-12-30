const plugin = require('@salesforce/eslint-plugin-aura');

module.exports = [{
  languageOptions: { sourceType: 'script' },
  linterOptions: { reportUnusedDisableDirectives: false },
  plugins: { '@salesforce/aura': plugin },
  rules: Object.fromEntries(Object.keys(plugin.rules).map(rule => ['@salesforce/aura/' + rule, 'warn'])),
}];
