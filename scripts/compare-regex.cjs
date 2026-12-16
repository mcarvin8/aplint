// Run from the repository root after cargo build. See README for dependencies.
const { execFileSync } = require("node:child_process");
const { resolve } = require("node:path");
const { RegexEnginePlugin } = require("../target/regex-ref/node_modules/@salesforce/code-analyzer-regex-engine/dist/plugin.js");

const options = { encoding: "utf8", maxBuffer: 128 * 1024 * 1024 };
const key = (name, file, line, column) =>
    JSON.stringify([name, resolve(file), line, column]);

async function scan(engine, root) {
    const files = execFileSync("rg", ["--files", "--null", "--", root], options)
        .split("\0").filter(Boolean).map(file => resolve(file));
    const workspace = {
        getWorkspaceId: () => root,
        getTargetedFiles: async () => files,
    };
    const names = (await engine.describeRules({})).map(rule => rule.name);
    const { violations } = await engine.runRules(names, { workspace });
    return { files: files.length, violations };
}

async function compare(engine, root) {
    const { files, violations } = await scan(engine, root);
    const findings = JSON.parse(execFileSync(process.env.APLINT || "target/debug/aplint", [
        "check", "--isolated", "--exit-zero", "--select", "regex", "--format", "json", "--", root,
    ], options));

    const { differences } = parity(violations, findings);
    console.log(root, files, "files,", violations.length, "Salesforce findings,",
        findings.length, "aplint findings,", differences.length, "differing locations");
    for (const [location, diff] of differences.slice(0, 20)) {
        console.log(diff > 0 ? "extra" : "missing", Math.abs(diff), location);
    }
    if (differences.length) process.exitCode = 1;
}

function parity(violations, findings) {
    // Count repeats as well as missing locations.
    const delta = new Map();
    function record(location, diff) {
        delta.set(location, (delta.get(location) || 0) + diff);
    }
    for (const v of violations) {
        const c = v.codeLocations[v.primaryLocationIndex];
        record(key(v.ruleName, c.file, c.startLine, c.startColumn), -1);
    }
    for (const d of findings) {
        record(key(d.rule, d.path, d.line, d.column), 1);
    }
    const differences = [...delta].filter(([, diff]) => diff !== 0);
    const counts = Object.create(null);
    const row = name => counts[name] ??= { both: 0, salesforce: 0, aplint: 0 };
    for (const v of violations) row(v.ruleName).both++;
    for (const [location, diff] of differences) {
        const rule = row(JSON.parse(location)[0]);
        if (diff < 0) {
            rule.salesforce -= diff;
            rule.both += diff;
        } else {
            rule.aplint += diff;
        }
    }
    return { counts, differences };
}

async function main() {
    const roots = process.argv.slice(2);
    if (!roots.length) throw new Error("Pass one or more project directories");
    const engine = await new RegexEnginePlugin().createEngine("regex", {});
    if (roots[0] === "--reference") {
        const { violations } = await scan(engine, roots[1]);
        process.stdout.write(JSON.stringify(violations));
        return;
    }
    for (const root of roots) await compare(engine, root);
}

module.exports = { parity };
if (require.main === module) main().catch(error => {
    console.error(error);
    process.exitCode = 1;
});
