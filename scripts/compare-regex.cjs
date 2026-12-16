// Run from the repository root after cargo build. See README for dependencies.
const { execFileSync } = require("node:child_process");
const { resolve } = require("node:path");
const { RegexEnginePlugin } = require("../target/regex-ref/node_modules/@salesforce/code-analyzer-regex-engine/dist/plugin.js");

const options = { encoding: "utf8", maxBuffer: 128 * 1024 * 1024 };
const key = (name, file, line, column) =>
    JSON.stringify([name, resolve(file), line, column]);

async function compare(engine, root) {
    const files = execFileSync("rg", ["--files", "--null", "--", root], options)
        .split("\0").filter(Boolean).map(file => resolve(file));
    const workspace = {
        getWorkspaceId: () => root,
        getTargetedFiles: async () => files,
    };
    const names = (await engine.describeRules({})).map(rule => rule.name);
    const { violations } = await engine.runRules(names, { workspace });
    const findings = JSON.parse(execFileSync(process.env.APLINT || "target/debug/aplint", [
        "check", "--isolated", "--exit-zero", "--select", "regex", "--format", "json", "--", root,
    ], options));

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
    console.log(root, files.length, "files,", violations.length, "Salesforce findings,",
        findings.length, "aplint findings,", differences.length, "differing locations");
    for (const [location, diff] of differences.slice(0, 20)) {
        console.log(diff > 0 ? "extra" : "missing", Math.abs(diff), location);
    }
    if (differences.length) process.exitCode = 1;
}

async function main() {
    const roots = process.argv.slice(2);
    if (!roots.length) throw new Error("Pass one or more project directories");
    const engine = await new RegexEnginePlugin().createEngine("regex", {});
    for (const root of roots) await compare(engine, root);
}

main().catch(error => {
    console.error(error);
    process.exitCode = 1;
});
