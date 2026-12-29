// One fresh Code Analyzer process per sample. No Salesforce CLI or project config.
const { createRequire } = require('node:module');
const { resolve } = require('node:path');
const { readFileSync } = require('node:fs');
const load = createRequire(resolve(process.env.LWC_ENGINE || 'target/lwc-engine', 'package.json'));
const { ConfigValueExtractor, Workspace } = load('@salesforce/code-analyzer-engine-api');
const plugin = load('@salesforce/code-analyzer-eslint-engine').createEnginePlugin();

async function scan(root, workingFolder, inventory, verify, fixtureConfig) {
  const settings = fixtureConfig ? { eslint_config_file: fixtureConfig } : {};
  const config = await plugin.createEngineConfig('eslint', new ConfigValueExtractor(settings, '', root));
  const engine = await plugin.createEngine('eslint', config);
  const workspace = new Workspace('lwc', [root]);
  const names = JSON.parse(readFileSync(inventory, 'utf8'));
  const { violations } = await engine.runRules(names, { workspace, workingFolder });
  if (verify) {
    const available = new Set((await engine.describeRules({ workspace })).map(r => r.name));
    for (const name of names) {
      if (!available.has(name)) throw new Error('Unavailable ESLint rule: ' + name);
    }
    // Inspect the pinned engine's cached discovery result outside timed runs.
    const { filesToScan } = await engine.getESLintContext(workspace, () => {});
    return { violations, filesToScan };
  }
  return violations;
}

scan(...process.argv.slice(2)).then(result => process.stdout.write(JSON.stringify(result)));
