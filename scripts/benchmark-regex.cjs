// Measure fresh processes, including discovery, text filtering and JSON output.
const { execFileSync } = require("node:child_process");
const { existsSync, mkdirSync, readFileSync, writeFileSync } = require("node:fs");
const { resolve } = require("node:path");
const { parity } = require("./compare-regex.cjs");

const env = process.env;
const out = resolve(env.OUT || "target/compare-regex-out");
const corpus = resolve(env.CORPUS || "target/compare-regex-work/corpus");
const runs = Number(env.RUNS || 5);
if (!Number.isSafeInteger(runs) || runs < 2) throw new Error("RUNS must be an integer >= 2");
mkdirSync(out, { recursive: true });
const aplint = env.APLINT || "target/release/aplint";
const version = require("../target/regex-ref/node_modules/@salesforce/code-analyzer-regex-engine/package.json").version;
const rules = JSON.parse(execFileSync(aplint, ["rules", "--isolated", "--select", "regex", "--format", "json"]));
const totals = new Map(rules.map(r => [r.name, { both: 0, salesforce: 0, aplint: 0 }]));
const report = [
    "## aplint vs Salesforce Regex",
    "",
    execFileSync(aplint, ["--version"]).toString().trim() + " vs code-analyzer-regex-engine " + version +
        " on Node " + process.version + " with ripgrep discovery. Each run starts a fresh process and emits JSON.",
    "",
    "Mean \u00b1 sample standard deviation in ms over " + runs + " runs after one warmup. Peak RSS in MiB comes from a separate GNU time run on Linux.",
    "",
    "| Project | Commit | aplint (ms) | Regex (ms) | Speedup | aplint MiB | Regex MiB |",
    "|---|---|---:|---:|---:|---:|---:|",
];

function measure([bin, ...args]) {
    const start = performance.now();
    execFileSync(bin, args, { stdio: ["ignore", "ignore", "inherit"] });
    return performance.now() - start;
}

function collect(name, [bin, ...args]) {
    const rssFile = resolve(out, name + ".rss");
    const linux = process.platform === "linux";
    const command = linux ? ["/usr/bin/time", "-f", "%M", "-o", rssFile, bin, ...args] : [bin, ...args];
    const data = execFileSync(command[0], command.slice(1), { maxBuffer: 256 * 1024 * 1024 });
    writeFileSync(resolve(out, name + ".json"), data);
    return { findings: JSON.parse(data), rss: linux ? (Number(readFileSync(rssFile)) / 1024).toFixed(1) : "n/a" };
}

function stats(times) {
    const mean = times.reduce((a, b) => a + b) / times.length;
    const sd = Math.sqrt(times.reduce((sum, t) => sum + (t - mean) ** 2, 0) / (times.length - 1));
    return { mean, label: mean.toFixed(1) + " \u00b1 " + sd.toFixed(1) };
}

const results = [];
for (const line of readFileSync(resolve(__dirname, "corpus.txt"), "utf8").split(/\r?\n/)) {
    if (!line.trim() || line.trim().startsWith("#")) continue;
    const [name, repo] = line.trim().split(/\s+/);
    const root = resolve(corpus, name);
    if (!existsSync(root)) {
        mkdirSync(corpus, { recursive: true });
        execFileSync("git", ["clone", "--depth", "1", "https://github.com/" + repo + ".git", root]);
    }
    const sha = execFileSync("git", ["-C", root, "rev-parse", "--short", "HEAD"]).toString().trim();
    console.log("Benchmarking", name, sha);
    const commands = [
        [aplint, "check", "--isolated", "--exit-zero", "--select", "regex", "--format", "json", "--", root],
        [process.execPath, require.resolve("./compare-regex.cjs"), "--reference", root],
    ];
    const samples = [[], []];
    commands.forEach(measure);
    for (let i = 0; i < runs; i++) {
        for (const j of i % 2 ? [1, 0] : [0, 1]) samples[j].push(measure(commands[j]));
    }
    const [a, b] = samples.map(stats);
    const native = collect(name + ".aplint", commands[0]);
    const reference = collect(name + ".regex", commands[1]);
    const { counts, differences } = parity(reference.findings, native.findings);
    for (const [rule, count] of Object.entries(counts)) {
        if (!totals.has(rule)) totals.set(rule, { both: 0, salesforce: 0, aplint: 0 });
        const total = totals.get(rule);
        for (const key of Object.keys(total)) total[key] += count[key];
    }
    results.push({ name, repo, sha, aplint_ms: samples[0], regex_ms: samples[1], counts, differences });
    report.push(["", name, sha, a.label, b.label, (b.mean / a.mean).toFixed(2) + "\u00d7", native.rss, reference.rss, ""].join("|"));
}
if (!results.length) throw new Error("Empty corpus");
const geomean = Math.exp(results.reduce((sum, r) =>
    sum + Math.log(stats(r.regex_ms).mean / stats(r.aplint_ms).mean), 0) / results.length);
report.push("", "Geometric mean speedup across projects is " + geomean.toFixed(2) + "\u00d7.");
report.push("", "### Regex findings by rule", "", "Matches include file, line, column and repeated findings.", "",
    "| Rule | Both tools | Only Regex | Only aplint |", "|---|---:|---:|---:|");
for (const [name, t] of totals) report.push(["", name, t.both, t.salesforce, t.aplint, ""].join("|"));
writeFileSync(resolve(out, "samples.json"), JSON.stringify(results, null, 2));
writeFileSync(resolve(out, "summary.md"), report.join("\n") + "\n");
