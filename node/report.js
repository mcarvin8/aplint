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

function render(results, mode) {
  buttons.forEach((b, i) => b.setAttribute("aria-pressed", String(i === mode)));
  table.replaceChildren();
  const unit = [" (ms)", " (MiB)", ""][mode];
  addRow(table.createTHead(), ["Scan", "Node" + unit, "Salesforce" + unit,
    mode === 2 ? "Node minus sf" : "sf / Node"], true);
  const body = table.createTBody();
  for (const r of results) {
    const values = [r.node, r.sf].map(t => [
      t.ms.reduce((a, b) => a + b) / t.ms.length, t.peakMiB, t.findings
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
  note.textContent = ["Mean of five runs.", "Sampled process-tree RSS.", "Counts include repeated findings."][mode]
    + " Bars compare tools within each row. The broad baseline uses different rules.";
}

fetch("results.json").then(response => response.json()).then(({results}) => {
  const delta = document.querySelector("#delta");
  const projects = ["Apex", "Large Apex"].map(label => results.find(r => r.label === label));
  addRow(delta.createTHead(), ["Rule", ...projects.map(p => p.project)], true);
  const body = delta.createTBody();
  const rules = new Set(projects.flatMap(p => Object.keys(p.delta)));
  for (const rule of [...rules].sort()) {
    addRow(body, [rule, ...projects.map(p => (p.delta[rule] > 0 ? "+" : "") + (p.delta[rule] || 0))]);
  }
  buttons.forEach((b, i) => b.onclick = () => render(results, i));
  render(results, 0);
}).catch(() => { note.textContent = "Unable to load results. See the release run below."; });
