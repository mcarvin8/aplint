//! Subflow calls across a workspace, for `CyclicSubflow` (AL701).
//!
//! Flow Scanner scans every flow as a root and follows subflow elements as
//! its crawl reaches them, pushing the caller on a stack. When a subflow
//! targets a flow already on that stack, it reports the subflow element in
//! the caller and abandons the rest of the caller's crawl. This module
//! replays that: [`Subflows::build`] records each flow's subflow calls in
//! crawl order and runs the stack walk from every flow.
//!
//! Like Flow Scanner, a subflow resolves to a flow file in the same folder
//! whose name matches case-insensitively. A flow calling itself is not
//! followed (Flow Scanner asserts against it), and calls to a namespaced flow
//! (`ns__Name`) are not followed.

use super::{Flow, child_text, crawl::Graph};
use rayon::prelude::*;
use std::collections::{HashMap, HashSet};
use std::path::Path;

/// Frames one root flow may push before the walk stops following subflows:
/// diamonds of subflow calls can make the walk exponential.
const MAX_FRAMES_PER_ROOT: usize = 100_000;

/// A subflow element that closes a cycle of subflow calls.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Cycle {
    pub line: usize,
    pub column: usize,
    /// The subflow element's name.
    pub element: String,
    /// The flow it calls.
    pub target: String,
}

/// A subflow element Flow Scanner would follow.
struct Call {
    /// Index of the target flow.
    target: usize,
    /// The element's input assignments, standing in for the input dataflows
    /// Flow Scanner compares to reuse an earlier call's result.
    inputs: String,
    line: usize,
    column: usize,
    element: String,
}

/// One flow's crawl: each step's subflow call, if it makes one.
#[derive(Default)]
struct Crawl {
    /// Flow Scanner can build a frame for the flow.
    valid: bool,
    /// The flow has an output variable. Flow Scanner only reuses the result
    /// of an earlier call to a flow that returns some.
    outputs: bool,
    steps: Vec<Option<Call>>,
}

/// The cyclic subflow calls found in a set of flows, by path.
#[derive(Default)]
pub struct Subflows {
    cycles: HashMap<String, Vec<Cycle>>,
}

impl Subflows {
    /// Walk the subflow calls of `flows` (`(path, source)` pairs), as Flow
    /// Scanner does with each of them as the root.
    pub fn build(flows: &[(String, String)]) -> Self {
        // (folder, lowercase name) -> index
        let index: HashMap<(&Path, String), usize> = flows
            .iter()
            .enumerate()
            .filter_map(|(i, (p, _))| Some(((folder(p), label(p)?), i)))
            .collect();
        let crawls: Vec<Crawl> = flows
            .par_iter()
            .map(|(p, src)| crawl(p, src, &index))
            .collect();
        let found: HashSet<(usize, usize)> = (0..flows.len())
            .into_par_iter()
            .filter(|&i| crawls[i].steps.iter().any(Option::is_some))
            .flat_map_iter(|root| walk(root, &crawls))
            .collect();
        let mut cycles: HashMap<String, Vec<Cycle>> = HashMap::new();
        for (flow, step) in found {
            let Some(c) = &crawls[flow].steps[step] else {
                continue;
            };
            cycles
                .entry(flows[flow].0.clone())
                .or_default()
                .push(Cycle {
                    line: c.line,
                    column: c.column,
                    element: c.element.clone(),
                    target: label_of(&flows[c.target].0),
                });
        }
        for v in cycles.values_mut() {
            v.sort_by_key(|c| (c.line, c.column));
            v.dedup();
        }
        Subflows { cycles }
    }

    /// Cycles closed by subflow elements of the flow at `path`.
    pub fn cycles(&self, path: &str) -> &[Cycle] {
        self.cycles.get(path).map_or(&[], Vec::as_slice)
    }
}

pub(super) fn folder(path: &str) -> &Path {
    Path::new(path).parent().unwrap_or(Path::new(""))
}

/// Flow Scanner's local label: the file name before the extension and any
/// `-`, lowercased.
pub(super) fn label(path: &str) -> Option<String> {
    let file = Path::new(path).file_name()?.to_str()?;
    let name = super::flow_name(file)?;
    Some(name.split('-').next()?.to_lowercase())
}

fn label_of(path: &str) -> String {
    let file = Path::new(path).file_name().and_then(|f| f.to_str());
    file.and_then(super::flow_name).unwrap_or(path).to_string()
}

/// The flow at `path` as Flow Scanner executes it: whether it can, and the
/// subflow call (to a resolvable flow other than itself) at each crawl step.
fn crawl(path: &str, src: &str, index: &HashMap<(&Path, String), usize>) -> Crawl {
    let Some(flow) = Flow::parse(src).filter(Flow::is_scannable) else {
        return Crawl::default();
    };
    let Some(graph) = Graph::build(&flow) else {
        return Crawl::default();
    };
    let mut steps = Vec::new();
    // Only flows with subflow elements can continue a cycle.
    if src.contains("subflows") {
        let dir = folder(path);
        let me = label(path);
        graph.crawl(|seg, _| {
            for &(el, tag) in &seg.traversed {
                steps.push(if tag == "subflows" {
                    call(&flow, &graph, el, dir, me.as_deref(), index)
                } else {
                    None
                });
            }
        });
    }
    let outputs = flow
        .root()
        .children()
        .any(|n| super::child_text(n, "isOutput").is_some_and(|t| t.trim() == "true"));
    Crawl {
        valid: true,
        outputs,
        steps,
    }
}

fn call(
    flow: &Flow,
    graph: &Graph,
    el: Option<&str>,
    dir: &Path,
    me: Option<&str>,
    index: &HashMap<(&Path, String), usize>,
) -> Option<Call> {
    let node = graph.get(el)?;
    let name = child_text(node, "flowName")?.to_lowercase();
    if name.contains("__") || Some(name.as_str()) == me {
        return None;
    }
    let &target = index.get(&(dir, name))?;
    let mut inputs = String::new();
    for a in super::children(node, "inputAssignments") {
        for t in a.descendants().filter(|d| d.is_text()) {
            inputs.push_str(t.text().unwrap_or_default());
            inputs.push('\u{1f}');
        }
        inputs.push('\u{1e}');
    }
    let (line, column) = flow.position(node);
    Some(Call {
        target,
        inputs,
        line,
        column,
        element: el.unwrap_or_default().to_string(),
    })
}

/// Flow Scanner's stack walk from `root`: the `(flow, step)` pairs whose
/// call targets a flow already on the stack.
fn walk(root: usize, crawls: &[Crawl]) -> Vec<(usize, usize)> {
    let mut found = Vec::new();
    let mut stack = vec![root];
    let mut budget = MAX_FRAMES_PER_ROOT;
    frame(root, crawls, &mut stack, &mut found, &mut budget);
    found
}

/// Execute the frame on top of `stack`, as Flow Scanner's `Frame.execute`
/// and `Stack.run` do for subflows.
fn frame(
    flow: usize,
    crawls: &[Crawl],
    stack: &mut Vec<usize>,
    found: &mut Vec<(usize, usize)>,
    budget: &mut usize,
) {
    // Flow Scanner checks the frames below the current one.
    let parents = stack.len() - 1;
    // Targets and inputs already called: Flow Scanner reuses their outputs
    // ("Carnac"), comparing input dataflows where aplint compares the input
    // assignments.
    let mut called: HashSet<(usize, &str)> = HashSet::new();
    // Set when a child frame returns: Flow Scanner's stale `child_spawned`
    // flag makes it skip subflow handling at the next crawl step.
    let mut skip = false;
    for (i, step) in crawls[flow].steps.iter().enumerate() {
        if std::mem::take(&mut skip) {
            continue;
        }
        let Some(call) = step else { continue };
        let target = &crawls[call.target];
        if !target.valid
            || (target.outputs && called.contains(&(call.target, call.inputs.as_str())))
        {
            continue;
        }
        if stack[..parents].contains(&call.target) {
            found.push((flow, i));
            // The caller's crawl is abandoned.
            return;
        }
        called.insert((call.target, &call.inputs));
        skip = true;
        if *budget == 0 {
            continue;
        }
        *budget -= 1;
        stack.push(call.target);
        frame(call.target, crawls, stack, found, budget);
        stack.pop();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A flow whose subflow elements call `targets` in a chain.
    fn flow(targets: &[&str]) -> String {
        let mut s = String::from(
            "<Flow><label>F</label><start><connector><targetReference>s0</targetReference></connector></start>",
        );
        for (i, t) in targets.iter().enumerate() {
            let next = if i + 1 < targets.len() {
                format!(
                    "<connector><targetReference>s{}</targetReference></connector>",
                    i + 1
                )
            } else {
                String::new()
            };
            s.push_str(&format!(
                "<subflows><name>s{i}</name>{next}<flowName>{t}</flowName></subflows>"
            ));
        }
        s.push_str("</Flow>");
        s
    }

    fn found(flows: &[(&str, String)]) -> Vec<(String, String)> {
        let owned: Vec<(String, String)> = flows
            .iter()
            .map(|(p, s)| (p.to_string(), s.clone()))
            .collect();
        let ws = Subflows::build(&owned);
        let mut out = Vec::new();
        for (p, _) in flows {
            for c in ws.cycles(p) {
                out.push((p.to_string(), c.element.clone()));
            }
        }
        out.sort();
        out
    }

    fn pairs(v: &[(&str, &str)]) -> Vec<(String, String)> {
        v.iter()
            .map(|(a, b)| (a.to_string(), b.to_string()))
            .collect()
    }

    #[test]
    fn two_flow_cycle_reports_both_sides() {
        let got = found(&[
            ("f/A.flow-meta.xml", flow(&["b"])),
            ("f/B.flow-meta.xml", flow(&["A"])),
        ]);
        assert_eq!(
            got,
            pairs(&[("f/A.flow-meta.xml", "s0"), ("f/B.flow-meta.xml", "s0")])
        );
    }

    #[test]
    fn self_calls_other_folders_and_namespaces_are_not_followed() {
        assert!(found(&[("f/A.flow-meta.xml", flow(&["A"]))]).is_empty());
        let other_folder = [
            ("f/A.flow-meta.xml", flow(&["B"])),
            ("g/B.flow-meta.xml", flow(&["A"])),
        ];
        assert!(found(&other_folder).is_empty());
        let namespaced = [
            ("f/A.flow-meta.xml", flow(&["ns__B"])),
            ("f/B.flow-meta.xml", flow(&["A"])),
        ];
        assert!(found(&namespaced).is_empty());
    }

    #[test]
    fn step_after_a_returned_subflow_is_skipped() {
        // A calls C and then B: Flow Scanner skips the call to B when C
        // returns, so it never sees the cycle A -> B -> A.
        let got = found(&[
            ("f/A.flow-meta.xml", flow(&["C", "B"])),
            ("f/B.flow-meta.xml", flow(&["A"])),
            ("f/C.flow-meta.xml", flow(&[])),
        ]);
        assert!(got.is_empty());
        // Without C, it does.
        let got = found(&[
            ("f/A.flow-meta.xml", flow(&["B"])),
            ("f/B.flow-meta.xml", flow(&["A"])),
        ]);
        assert_eq!(got.len(), 2);
    }

    #[test]
    fn cycle_abandons_the_rest_of_the_caller() {
        // From root B: A's call back to B is reported and A is abandoned.
        // From root A: B's call to A is reported.
        let got = found(&[
            ("f/A.flow-meta.xml", flow(&["B", "X"])),
            ("f/B.flow-meta.xml", flow(&["A"])),
        ]);
        assert_eq!(
            got,
            pairs(&[("f/A.flow-meta.xml", "s0"), ("f/B.flow-meta.xml", "s0")])
        );
    }
}
