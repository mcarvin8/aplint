// Probe Code Analyzer's effective rule inventory in isolated JS and TS workspaces.
const assert = require('node:assert/strict');
const fs = require('node:fs');
const { createRequire } = require('node:module');
const { tmpdir } = require('node:os');
const { join, resolve } = require('node:path');
const load = createRequire(resolve(process.env.LWC_ENGINE || 'target/lwc-engine', 'package.json'));
const { ConfigValueExtractor, Workspace, EventType } = load('@salesforce/code-analyzer-engine-api');
const plugin = load('@salesforce/code-analyzer-eslint-engine').createEnginePlugin();
const lightning = name => /^@(lwc|salesforce\/lightning)\//.test(name);

async function probe(work, ext, project, mixed = false) {
  const id = mixed ? 'mixed' : project ? 'project' : ext;
  const root = join(work, id);
  const bundle = join(root, 'force-app/main/default/lwc/card');
  fs.mkdirSync(bundle, { recursive: true });
  if (project) {
    fs.writeFileSync(join(root, 'force-app/tsconfig.json'), JSON.stringify({
      compilerOptions: { experimentalDecorators: true }, include: ['**/*.ts'],
    }));
  }
  const source = [
    "import { LightningElement, api } from 'lwc';",
    "import 'wire-service';",
    "import find from '@salesforce/apex/Search.find';",
    "const unused = 1;",
    "export default class Card extends LightningElement {",
    ext === 'ts' ? "  @api title!: string;" : "  @api title;",
    "  run() { find('Acme'); new Event('ready'); }",
    "}",
  ];
  fs.writeFileSync(join(bundle, 'card.' + ext), source.join('\n'));
  if (mixed) fs.writeFileSync(join(bundle, 'helper.js'), "import 'wire-service';");
  const config = await plugin.createEngineConfig('eslint', new ConfigValueExtractor({}, '', root));
  const engine = await plugin.createEngine('eslint', config);
  const logs = [];
  engine.onEvent(EventType.LogEvent, event => logs.push(event.message));
  const workspace = new Workspace(id, [root]);
  const names = (await engine.describeRules({ workspace })).map(rule => rule.name);
  const selected = names.filter(name => lightning(name) || name === '@typescript-eslint/no-unused-vars');
  const { violations } = await engine.runRules(selected, { workspace, workingFolder: work });
  const lwc = names.filter(lightning).length;
  const typescript = names.filter(n => n.startsWith('@typescript-eslint/')).length;
  const errors = logs.filter(message => /Parsing error:/i.test(message));
  const hits = violations.map(v => v.codeLocations[0].file.split('.').at(-1) + ':' + v.ruleName).sort();
  console.log({ id, total: names.length, lwc, typescript, hits, parsingErrors: errors.length });
  assert.equal(lwc, mixed || ext === 'js' ? 48 : 0);
  assert.equal(typescript, ext === 'ts' ? 136 : 0);
  assert.equal(errors.length, ext === 'ts' && !project ? 1 : 0);
  const expected = [];
  if (project) expected.push('ts:@typescript-eslint/no-unused-vars');
  if (mixed || ext === 'js') expected.push('js:@lwc/lwc-platform/no-wire-service');
  if (ext === 'js') expected.push('js:@lwc/lwc/prefer-custom-event',
    'js:@salesforce/lightning/valid-apex-method-invocation');
  assert.deepEqual(hits, expected.sort());
}

async function main() {
  const work = fs.mkdtempSync(join(tmpdir(), 'aplint-ts-'));
  try {
    await probe(work, 'js', false);
    await probe(work, 'ts', true);
    await probe(work, 'ts', true, true);
    await probe(work, 'ts', false);
  } finally {
    fs.rmSync(work, { recursive: true, force: true });
  }
}
main();
