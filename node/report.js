const table = document.querySelector("#data");
const note = document.querySelector("#note");
const buttons = [...document.querySelectorAll("#metrics button")];
const format = value => value.toLocaleString("en-US", {maximumFractionDigits: 1});

function addRow(parent, cells, header = false) {
  const row = parent.insertRow();
  return cells.map((text, i) => {
    const cell = document.createElement(header || !i ? "th" : "td");
    if (header || !i) cell.scope = header ? "col" : "row";
    if (i) cell.className = "num";
    cell.textContent = text;
    row.append(cell);
    return cell;
  });
}

function render(results, mode, runs) {
  buttons.forEach((b, i) => b.setAttribute("aria-pressed", String(i === mode)));
  table.replaceChildren();
  const unit = [" (ms)", " (MiB)", ""][mode];
  addRow(table.createTHead(), ["Scan", "Node" + unit, "Salesforce" + unit,
    mode === 2 ? "Node minus sf" : "sf / Node"], true);
  const body = table.createTBody();
  for (const r of results) {
    const values = [r.node, r.sf].map(t => [
      mean(t), t.peakMiB, t.findings
    ][mode]);
    const [a, b] = values;
    const cells = addRow(body, [r.label, format(a), format(b),
      mode === 2 ? format(a - b) : (b / a).toFixed(1) + "x"]);
    const project = document.createElement("small");
    project.textContent = r.project;
    cells[0].append(project);
    values.forEach((v, i) => {
      const track = document.createElement("div");
      track.className = "track";
      const bar = document.createElement("div");
      bar.style.width = (100 * v / Math.max(1, a, b)) + "%";
      track.append(bar);
      cells[i+1].append(track);
    });
  }
  note.textContent = ["Mean of " + runs + " runs.", "Sampled process-tree RSS.", "Counts include repeated findings."][mode]
    + " Bars compare tools within each row. The broad baseline uses different rules.";
}

const picker = document.querySelector("#release");
const repo = "https://github.com/mcarvin8/aplint-node";
const byId = id => document.getElementById(id);
const mean = tool => tool.ms.reduce((a, b) => a + b) / tool.ms.length;

async function report(tag) {
  const file = tag + ".json";
  const data = await (await fetch(file, {cache: "no-cache"})).json();
  if (tag !== picker.value) return;
  const {results, runs} = data;
  const combined = results.find(r => r.label === "Combined");
  byId("highlight").textContent = "On the combined Apex, Flow and Regex scan of " +
    combined.project + ", aplint took " + format(mean(combined.node)) +
    " ms and Salesforce Code Analyzer took " + format(mean(combined.sf)) + " ms.";
  byId("npm").href = "https://www.npmjs.com/package/@mcarvin/aplint/v/" + tag.slice(1);
  byId("raw").href = file;
  byId("source").href = repo + "/blob/" + tag + "/scripts/salesforce.py";
  byId("runlink").href = repo + "/actions/runs/" + data.runId;
  byId("versions").textContent = [data.aplint, "Node " + data.node, data.sf,
    "Code Analyzer " + data.plugin].join(" / ");
  byId("history").hidden = tag !== "v0.1.1";
  const startup = byId("startup-table");
  startup.replaceChildren();
  byId("startup").hidden = !data.startupMs;
  if (data.startupMs) {
    byId("startup-note").textContent = "Mean of " + runs +
      " fresh processes per command after one warmup. No project files are linted.";
    addRow(startup.createTHead(), ["Command", "Mean time (ms)"], true);
    const samples = startup.createTBody();
    for (const [command, ms] of Object.entries(data.startupMs)) {
      addRow(samples, [command, format(mean({ms}))]);
    }
  }
  const delta = byId("delta");
  delta.replaceChildren();
  addRow(delta.createTHead(), ["Scan", "Rule", "Node", "Salesforce", "Difference"], true);
  const body = delta.createTBody();
  for (const row of results) {
    for (const [rule, count] of Object.entries(row.delta).sort()) {
      addRow(body, [row.label, rule, format(row.node.byRule[rule] || 0),
        format(row.sf.byRule[rule] || 0), (count > 0 ? "+" : "") + format(count)]);
    }
  }
  if (!body.rows.length) addRow(body, ["No per-rule count differences"]);
  buttons.forEach((b, i) => b.onclick = () => render(results, i, runs));
  render(results, 0, runs);
}

function failed() {
  note.textContent = "Unable to load this release. Try another version or reload the page.";
}

fetch("index.json", {cache: "no-cache"}).then(response => response.json()).then(entries => {
  for (const {tag, date} of entries) picker.add(new Option(tag + " / " + date, tag));
  picker.onchange = () => {
    const tag = picker.value;
    picker.disabled = true;
    report(tag).catch(() => {
      picker.value = picker.dataset.current;
      failed();
    }).finally(() => {
      picker.disabled = false;
      picker.dataset.current = picker.value;
    });
  };
  picker.dataset.current = picker.value;
  picker.onchange();
}).catch(failed);
