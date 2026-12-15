//! Code Analyzer Flow Scanner's dataflow ("taint") analysis within one flow,
//! ported from its Python (`flow_scanner/branch_state.py`, `flows.py`,
//! `wire.py`, `flow_parser/parse.py` and `expression_parser.py`) for the
//! rules that ask whether user input or the triggering record reaches a
//! database element.
//!
//! Each variable has a *flow vector*: the influence paths that reach it, per
//! property. Elements are visited in crawl order; assignments and element
//! outputs (`wire`) push the influencer's paths onto the influenced variable.
//! A path remembers the statements it went through, which only matters for
//! telling paths apart, and its origin (the variable whose initial value it
//! started from), which is what the queries check.
//!
//! Flow Scanner's quirks are kept: a segment entered by a visitor that does
//! not directly continue the previous one starts again from the initial
//! values (its `get_last_ancestor` never finds an ancestor), and a flow whose
//! scan would raise an exception reports only what it found before.
//! Subflows are not followed.

use super::crawl::{Graph, Visit};
use super::{Flow, Node, child, children, name, named_elements, tag};
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::rc::Rc;

/// Database elements whose inputs the user-data queries check.
const DB_TAGS: &[&str] = &[
    "recordUpdates",
    "recordLookups",
    "recordCreates",
    "recordDeletes",
];

/// Findings of the three dataflow queries, as element nodes.
#[derive(Default)]
pub struct Taint<'f, 'a> {
    /// `PreventPassingUserDataIntoElementWithSharing`.
    pub with_sharing: Vec<Node<'f, 'a>>,
    /// `PreventPassingUserDataIntoElementWithoutSharing`.
    pub without_sharing: Vec<Node<'f, 'a>>,
    /// `SameRecordUpdate`.
    pub same_record: Vec<Node<'f, 'a>>,
}

/// Runs the analysis on a flow whose graph Flow Scanner could build.
pub fn analyze<'f, 'a>(flow: &'f Flow<'a>, graph: &Graph<'f, 'a>) -> Taint<'f, 'a> {
    let mut out = Taint::default();
    let Some(mut e) = Engine::new(flow, graph) else {
        return out;
    };
    let mut prev: Option<Visit<'f>> = None;
    let mut aborted = false;
    let mut found: Vec<(u8, Node<'f, 'a>)> = Vec::new();
    graph.crawl_visits(|seg, visit| {
        if aborted {
            return;
        }
        // The influence map a segment starts from (`load_crawl_step`).
        // (A segment's first step never has the previous step's visitor.)
        let inherit = prev
            .as_ref()
            .is_some_and(|p| p.at_root() || visit.extends(p));
        if !inherit {
            e.map.clear();
        }
        prev = Some(visit.clone());
        for &(el, _) in &seg.traversed {
            let Some(elem) = graph.get(el) else { continue };
            if e.wire(elem).is_err() {
                aborted = true;
                return;
            }
            e.query(elem, &mut found);
        }
    });
    let mut seen = HashSet::new();
    for (q, n) in found {
        if seen.insert((q, n.id())) {
            match q {
                0 => out.with_sharing.push(n),
                1 => out.without_sharing.push(n),
                _ => out.same_record.push(n),
            }
        }
    }
    out
}

/// A Python exception that ends the scan of the flow.
struct Abort;

type Sym = u32;

/// An influence path: where it starts and ends, and which statements it
/// went through (`InfluencePath`).
#[derive(Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
struct Path {
    hist: u32,
    influencer: Sym,
    influencer_prop: Option<Sym>,
    influenced: Sym,
    influenced_prop: Option<Sym>,
}

/// `_restrict`: the path through property `prop` of both ends.
fn restrict(p: Path, prop: Option<Sym>) -> Path {
    match prop {
        None => p,
        Some(_) => {
            let mut p = p;
            p.influencer_prop = prop;
            p.influenced_prop = prop;
            p
        }
    }
}

/// Per property, the paths that override a default path (`None`: none).
type Overrides = BTreeMap<Sym, Option<BTreeSet<Path>>>;

/// A variable's flow vector: default paths and their property overrides.
type Vector = BTreeMap<Path, Option<Overrides>>;

/// How a name resolves (`Parser.resolve_by_name`), by the kind of element
/// or global it starts with.
#[derive(Clone, Copy, PartialEq)]
enum Kind {
    /// A global like `$Api` that is never split.
    Singleton,
    /// Elements whose outputs are named `element.output`.
    Grouped,
    Other,
}

const GLOBALS_RECORD: &[&str] = &["$Record", "$Record__Prior", "$User", "$Event"];
const GLOBALS_SINGLETON: &[&str] = &[
    "$Api",
    "$Client",
    "$Flow",
    "$Label",
    "$Permission",
    "$Organization",
    "$Profile",
    "$System",
    "$UserRole",
];
const GLOBALS_GROUP: &[&str] = &["$Input", "$Output", "$Setup", "$CustomMetadata"];

/// Tags `build_vartype_from_elem` gives a type to: named elements with
/// other tags are not variables.
const TYPED_TAGS: &[&str] = &[
    "actionCalls",
    "actions",
    "apexPluginCalls",
    "assignments",
    "capabilityTypes",
    "choices",
    "collectionProcessors",
    "constants",
    "customErrors",
    "customProperties",
    "decisions",
    "ends",
    "dynamicChoiceSets",
    "exitActionInputParameters",
    "entryActionInputParameters",
    "fields",
    "formulas",
    "textTemplates",
    "inputAssignments",
    "inputs",
    "inputParameters",
    "loops",
    "orchestratedStages",
    "outputAssignments",
    "outputParameters",
    "recordCreates",
    "recordDeletes",
    "recordLookups",
    "recordRollbacks",
    "recordUpdates",
    "rules",
    "scheduledPaths",
    "screens",
    "stageSteps",
    "stages",
    "subflows",
    "transforms",
    "variables",
    "waitEvents",
    "waits",
];

const LITERAL: &str = "** STRING LITERAL **";

/// `get_text_of_tag`: the text of `n`'s only child named `t`, if not empty.
fn text_of<'a>(n: Node<'a, '_>, t: &'static str) -> Option<&'a str> {
    let mut it = children(n, t);
    let c = it.next()?;
    if it.next().is_some() {
        return None;
    }
    c.text().filter(|s| !s.is_empty())
}

/// `is_auto_store`.
fn auto_store(n: Node) -> Option<bool> {
    child(n, "storeOutputAutomatically").map(|c| c.text() == Some("true"))
}

/// Descendant elements named `t` (`findall('.//t')`).
fn descendants<'a, 'i>(n: Node<'a, 'i>, t: &'static str) -> impl Iterator<Item = Node<'a, 'i>> {
    super::descendants(n, t)
}

/// `get_sinks_from_field_values` over `.//tag`: `(field, operator, variable)`.
fn field_values<'a>(el: Node<'a, '_>, t: &'static str) -> Vec<(&'a str, Option<&'a str>, &'a str)> {
    let mut out = Vec::new();
    for f in descendants(el, t) {
        let (mut field, mut op, mut var) = (None, None, None);
        for c in f.children().filter(|c| c.is_element()) {
            match tag(c) {
                "field" => field = c.text(),
                "operator" => op = c.text().filter(|s| !s.is_empty()),
                "value" => {
                    for r in c.children().filter(|r| tag(*r) == "elementReference") {
                        var = r.text();
                    }
                }
                _ => {}
            }
        }
        if let (Some(field), Some(var)) = (field, var) {
            out.push((field, op, var));
        }
    }
    out
}

#[derive(Clone, Copy, PartialEq)]
enum RunMode {
    WithoutSharing,
    WithSharing,
    Other,
}

#[derive(Clone, Copy, PartialEq)]
enum Trigger {
    None,
    AfterSave,
    Other,
}

struct Engine<'g, 'f, 'a> {
    graph: &'g Graph<'f, 'a>,
    flow: &'f Flow<'a>,
    names: HashMap<String, Sym>,
    strs: Vec<String>,
    /// Statements, by their fields; each one's influencer.
    stmts: HashMap<(Sym, Sym, Option<Sym>, Sym, usize), u32>,
    stmt_influencer: Vec<Sym>,
    /// Statement sequences, and the first statement of each.
    hists: HashMap<Rc<[u32]>, u32>,
    hist_items: Vec<Rc<[u32]>>,
    combined: HashMap<(u32, u32), u32>,
    kinds: HashMap<Sym, Kind>,
    resolved: HashMap<Sym, (Sym, Option<Sym>)>,
    formulas: HashMap<Sym, BTreeSet<Path>>,
    map: HashMap<Sym, Rc<Vector>>,
    literal: Sym,
    /// Which queries can report, and what they need.
    mode: RunMode,
    sources: HashSet<Sym>,
    /// `SameRecordUpdate`: the trigger object and `{$Record}`.
    same_record: Option<(&'f str, HashSet<Sym>)>,
}

impl<'g, 'f, 'a> Engine<'g, 'f, 'a> {
    /// Sets up the state, or `None` when no query can report (or Flow
    /// Scanner would fail on the flow before crawling it).
    fn new(flow: &'f Flow<'a>, graph: &'g Graph<'f, 'a>) -> Option<Self> {
        let root = flow.root();
        let starts: Vec<_> = children(root, "start").collect();
        let trigger = match &starts[..] {
            [s] => {
                let mut tt = children(*s, "triggerType");
                match (tt.next(), tt.next()) {
                    (Some(t), None) => match t.text().map(str::to_ascii_lowercase).as_deref() {
                        Some("recordaftersave") => Trigger::AfterSave,
                        _ => Trigger::Other,
                    },
                    _ => Trigger::None,
                }
            }
            _ => Trigger::None,
        };
        let mode = if trigger != Trigger::None {
            RunMode::WithoutSharing
        } else {
            let pt = match child(root, "processType") {
                // `processType.text.lower()` raises on an empty element.
                Some(p) => Some(p.text()?.to_ascii_lowercase()),
                None => None,
            };
            let screen = pt.as_deref() == Some("flow") || child(root, "screens").is_some();
            match pt.as_deref() {
                _ if screen => Self::declared_mode(flow),
                Some("workflow") => RunMode::WithoutSharing,
                Some("invocableprocess") => RunMode::Other,
                _ => Self::declared_mode(flow),
            }
        };
        let same_record = (trigger == Trigger::AfterSave)
            .then(|| {
                let [s] = &starts[..] else { return None };
                let mut objs = children(*s, "object");
                match (objs.next(), objs.next()) {
                    (Some(o), None) => o.text().filter(|t| !t.is_empty()),
                    _ => None,
                }
            })
            .flatten();
        let any = |tags: &[&str]| root.children().any(|c| tags.contains(&tag(c)));
        let mut e = Engine {
            graph,
            flow,
            names: HashMap::new(),
            strs: Vec::new(),
            stmts: HashMap::new(),
            stmt_influencer: Vec::new(),
            hists: HashMap::new(),
            hist_items: Vec::new(),
            combined: HashMap::new(),
            kinds: HashMap::new(),
            resolved: HashMap::new(),
            formulas: HashMap::new(),
            map: HashMap::new(),
            literal: 0,
            mode,
            sources: HashSet::new(),
            same_record: None,
        };
        e.literal = e.sym(LITERAL);
        let user = mode != RunMode::Other && any(DB_TAGS);
        // Paths from `$Record` start where the flow names it.
        let record = same_record.is_some()
            && any(&["recordUpdates"])
            && flow.doc.input_text().contains("$Record");
        if !user && !record {
            return None;
        }
        e.build_kinds();
        if user {
            e.sources = e.tainted_inputs();
            if e.sources.is_empty() {
                e.mode = RunMode::Other;
            }
        }
        if let Some(obj) = same_record.filter(|_| record) {
            e.same_record = Some((obj, HashSet::from([e.sym("$Record")])));
        }
        if e.mode == RunMode::Other && e.same_record.is_none() {
            return None;
        }
        e.build_formulas()?;
        Some(e)
    }

    /// `get_run_mode` for a flow that is not a trigger or workflow.
    fn declared_mode(flow: &Flow) -> RunMode {
        match super::child_text(flow.root(), "runInMode").map(str::trim) {
            Some("SystemModeWithoutSharing") => RunMode::WithoutSharing,
            Some("SystemModeWithSharing") => RunMode::WithSharing,
            _ => RunMode::Other,
        }
    }

    fn sym(&mut self, s: &str) -> Sym {
        if let Some(&i) = self.names.get(s) {
            return i;
        }
        let i = self.strs.len() as Sym;
        self.strs.push(s.to_string());
        self.names.insert(s.to_string(), i);
        i
    }

    fn line(&self, n: Node) -> usize {
        self.flow.position(n).0
    }

    /// The variable types `_get_global_flow_data` records, as name kinds.
    fn build_kinds(&mut self) {
        for g in GLOBALS_RECORD
            .iter()
            .chain(GLOBALS_SINGLETON)
            .chain(GLOBALS_GROUP)
        {
            let kind = if GLOBALS_SINGLETON.contains(g) {
                Kind::Singleton
            } else if matches!(*g, "$Input" | "$Output" | "$Setup") {
                Kind::Grouped
            } else {
                Kind::Other
            };
            let s = self.sym(g);
            self.kinds.insert(s, kind);
        }
        for n in named_elements(self.flow) {
            let t = tag(n);
            if !TYPED_TAGS.contains(&t) {
                continue;
            }
            let Some(nm) = name(n) else { continue };
            let key = match t {
                "actions" => format!("{nm}.Results"),
                "stageSteps" => format!("{nm}.Outputs"),
                _ => nm.to_string(),
            };
            let kind = match t {
                "subflows" | "actions" | "actionCalls" | "apexPluginCalls" | "stageSteps" => {
                    Kind::Grouped
                }
                _ => Kind::Other,
            };
            let s = self.sym(&key);
            self.kinds.insert(s, kind);
        }
    }

    /// `get_tainted_inputs` for the top flow: screen input fields and input
    /// variables.
    fn tainted_inputs(&mut self) -> HashSet<Sym> {
        let root = self.flow.root();
        let mut names: Vec<&str> = descendants(root, "fields")
            .filter(|f| {
                f.children()
                    .any(|c| tag(c) == "fieldType" && c.text() == Some("InputField"))
            })
            .filter_map(name)
            .collect();
        names.extend(
            named_elements(self.flow)
                .filter(|v| {
                    tag(*v) == "variables"
                        && children(*v, "isInput").next().and_then(|c| c.text()) == Some("true")
                })
                .filter_map(name),
        );
        names.into_iter().map(|n| self.sym(n)).collect()
    }

    /// `resolve_by_name`: a name's variable and property.
    fn resolve(&mut self, name: Sym) -> (Sym, Option<Sym>) {
        if name == self.literal {
            return (name, None);
        }
        if let Some(&r) = self.resolved.get(&name) {
            return r;
        }
        let s = self.strs[name as usize].clone();
        let splits: Vec<&str> = s.split('.').collect();
        let n = splits.len();
        let mut res = (name, None);
        for i in 0..n {
            let tst = splits[..n - i].join(".");
            let Some(kind) = self
                .names
                .get(&tst)
                .and_then(|t| self.kinds.get(t))
                .copied()
            else {
                continue;
            };
            res = match kind {
                Kind::Singleton => (name, None),
                _ if tst.len() == s.len() => (self.sym(&tst), None),
                Kind::Grouped => {
                    let parent = format!("{tst}.{}", splits[n - i]);
                    if parent.len() == s.len() {
                        (self.sym(&parent), None)
                    } else {
                        let member = s[parent.len() + 1..].to_string();
                        (self.sym(&parent), Some(self.sym(&member)))
                    }
                }
                Kind::Other => {
                    let member = s[tst.len() + 1..].to_string();
                    (self.sym(&tst), Some(self.sym(&member)))
                }
            };
            break;
        }
        self.resolved.insert(name, res);
        res
    }

    /// The id of an `InfluenceStatement`.
    fn stmt(
        &mut self,
        influenced: Sym,
        influencer: Sym,
        element: Option<Sym>,
        comment: &str,
        line: usize,
    ) -> u32 {
        let comment = self.sym(comment);
        let key = (influenced, influencer, element, comment, line);
        if let Some(&i) = self.stmts.get(&key) {
            return i;
        }
        let i = self.stmt_influencer.len() as u32;
        self.stmt_influencer.push(influencer);
        self.stmts.insert(key, i);
        i
    }

    fn hist(&mut self, items: Rc<[u32]>) -> u32 {
        if let Some(&i) = self.hists.get(&items) {
            return i;
        }
        let i = self.hist_items.len() as u32;
        self.hist_items.push(items.clone());
        self.hists.insert(items, i);
        i
    }

    /// `InfluencePath.combine`.
    fn combine(&mut self, start: Path, end: Path) -> Path {
        let hist = match self.combined.get(&(start.hist, end.hist)) {
            Some(&h) => h,
            None => {
                let items: Rc<[u32]> = self.hist_items[start.hist as usize]
                    .iter()
                    .chain(self.hist_items[end.hist as usize].iter())
                    .copied()
                    .collect();
                let h = self.hist(items);
                self.combined.insert((start.hist, end.hist), h);
                h
            }
        };
        Path {
            hist,
            influencer: start.influencer,
            influencer_prop: start.influencer_prop,
            influenced: end.influenced,
            influenced_prop: end.influenced_prop,
        }
    }

    /// The variable a path started from (its first statement's influencer).
    fn origin(&self, p: Path) -> Sym {
        self.stmt_influencer[self.hist_items[p.hist as usize][0] as usize]
    }

    /// `_build_path_from_history` for one statement.
    fn stmt_path(
        &mut self,
        influenced: Sym,
        influencer: Sym,
        el: Option<Sym>,
        c: &str,
        line: usize,
    ) -> Path {
        let s = self.stmt(influenced, influencer, el, c, line);
        let hist = self.hist(Rc::from([s]));
        let (fp, fm) = self.resolve(influencer);
        let (lp, lm) = self.resolve(influenced);
        Path {
            hist,
            influencer: fp,
            influencer_prop: fm,
            influenced: lp,
            influenced_prop: lm,
        }
    }

    /// `_build_formula_map`: for each formula and text template, the paths
    /// from the variables it reads, through any formulas in between.
    fn build_formulas(&mut self) -> Option<()> {
        let root = self.flow.root();
        let mut raw: HashMap<Sym, Vec<(Sym, Sym, &'static str, usize)>> = HashMap::new();
        let mut order = Vec::new();
        for (el, is_template) in children(root, "textTemplates")
            .map(|e| (e, true))
            .chain(children(root, "formulas").map(|e| (e, false)))
        {
            let vars = if is_template {
                // `elem.find('text').text` raises without a `<text>`.
                let text = child(el, "text")?.text();
                match (text, text_of(el, "isViewedAsPlainText")) {
                    (None, Some("false")) => return None,
                    (None, _) => continue,
                    (Some(t), Some("false")) => extract(&strip_tags(t)),
                    (Some(t), _) => extract(t),
                }
            } else {
                match child(el, "expression")?.text() {
                    Some(x) => parse_expression(x),
                    None => continue,
                }
            };
            let Some(fname) = name(el) else { continue };
            let f = self.sym(fname);
            let line = self.line(el);
            let comment = if is_template {
                "Parsed from textTemplates"
            } else {
                "Parsed from formulas"
            };
            for v in vars {
                let v = self.sym(&v);
                if !raw.contains_key(&f) {
                    order.push(f);
                }
                raw.entry(f).or_default().push((f, v, comment, line));
            }
        }
        for &f in &order {
            let mut to_resolve: Vec<Path> = Vec::new();
            for &(i, v, c, l) in &raw[&f] {
                to_resolve.push(self.stmt_path(i, v, Some(i), c, l));
            }
            let mut seen = HashSet::new();
            let mut accum = BTreeSet::new();
            while let Some(cur) = to_resolve.pop() {
                if raw.contains_key(&cur.influencer) && seen.insert(cur.influencer) {
                    for &(i, v, c, l) in &raw[&cur.influencer] {
                        let p = self.stmt_path(i, v, Some(i), c, l);
                        let combined = self.combine(p, cur);
                        to_resolve.push(combined);
                    }
                } else {
                    accum.insert(cur);
                }
            }
            // Drop paths from formulas, and keep three per influencer. Flow Scanner
            // keeps the first three in its set order, which changes from run to run
            // (string hashing is seeded); these are the first three in path order.
            let mut counts: HashMap<Sym, usize> = HashMap::new();
            let kept = accum
                .into_iter()
                .filter(|p| !raw.contains_key(&p.influencer))
                .filter(|p| {
                    let c = counts.entry(p.influencer).or_insert(0);
                    *c += 1;
                    *c <= 3
                })
                .collect();
            self.formulas.insert(f, kept);
        }
        Some(())
    }

    /// `_get_or_make_FlowVector`: the vector of variable `var`, or its
    /// initial value.
    fn fv(&mut self, var: Sym, store: bool) -> Rc<Vector> {
        if let Some(v) = self.map.get(&var) {
            return v.clone();
        }
        let s = self.strs[var as usize].clone();
        let line = self.graph.get(Some(&s)).map_or(0, |n| self.line(n));
        let st = self.stmt(var, var, Some(var), "Initialization", line);
        let hist = self.hist(Rc::from([st]));
        let path = Path {
            hist,
            influencer: var,
            influencer_prop: None,
            influenced: var,
            influenced_prop: None,
        };
        let v = Rc::new(Vector::from([(path, None)]));
        if store {
            self.map.insert(var, v.clone());
        }
        v
    }

    /// `get_or_make_vector`.
    fn vector(&mut self, name: Sym, store: bool) -> Rc<Vector> {
        let (p, _) = self.resolve(name);
        self.fv(p, store)
    }

    // --- FlowVector operations (`flows.py`) ---

    /// `get_flows_by_prop`.
    fn flows_by_prop(&self, v: &Vector, member: Option<Sym>) -> BTreeSet<Path> {
        let mut out = BTreeSet::new();
        let mut seen = HashSet::new();
        for (d, pm) in v {
            let Some(pm) = pm else { continue };
            for (prop, set) in pm {
                if member.is_some_and(|m| m != *prop) {
                    continue;
                }
                match set {
                    None => {
                        if member.is_some() {
                            seen.insert(*d);
                            out.insert(restrict(*d, member));
                        }
                    }
                    Some(s) => {
                        for f in s {
                            seen.insert(*d);
                            out.insert(*f);
                        }
                    }
                }
            }
        }
        for d in v.keys() {
            if member.is_none() {
                out.insert(*d);
            } else if !seen.contains(d) {
                out.insert(restrict(*d, member));
            }
        }
        out
    }

    /// `add_vector`.
    fn add_vector(&self, a: &Vector, b: Option<&Vector>) -> Vector {
        let Some(b) = b else { return a.clone() };
        let mut out = Vector::new();
        for (x, pm) in a {
            if !b.contains_key(x) {
                out.insert(*x, pm.clone());
            }
        }
        for (d, pm) in b {
            match a.get(d) {
                Some(apm) => {
                    out.insert(*d, merge_override(*d, apm, pm));
                }
                None => {
                    out.insert(*d, pm.clone());
                }
            }
        }
        out
    }

    /// `push_via_flow`: `tail`'s paths extended by `ext` onto `influenced`.
    fn push_via_flow(
        &mut self,
        tail: &Vector,
        ext: Path,
        influenced: &Vector,
        assign: bool,
    ) -> Vector {
        if ext.influenced_prop.is_none() {
            let pushed = self.extend_by_path(tail, ext);
            if assign {
                pushed
            } else {
                self.add_vector(influenced, Some(&pushed))
            }
        } else {
            let to_extend = self.flows_by_prop(tail, ext.influencer_prop);
            if to_extend.is_empty() {
                return influenced.clone();
            }
            let accum: BTreeSet<Path> = to_extend
                .into_iter()
                .map(|f| self.combine(f, ext))
                .collect();
            assign_or_add(influenced, &accum, assign)
        }
    }

    /// `_extend_by_path`.
    fn extend_by_path(&mut self, v: &Vector, flow: Path) -> Vector {
        let mut out = Vector::new();
        match flow.influencer_prop {
            None => {
                for (d, pm) in v {
                    let pushed = self.combine(*d, flow);
                    let props = match pm {
                        None => None,
                        Some(pm) => {
                            let mut np = Overrides::new();
                            for (prop, set) in pm {
                                let Some(set) = set.as_ref().filter(|s| !s.is_empty()) else {
                                    continue;
                                };
                                let r = restrict(flow, Some(*prop));
                                let s = set.iter().map(|o| self.combine(*o, r)).collect();
                                np.insert(*prop, Some(s));
                            }
                            Some(np)
                        }
                    };
                    out.insert(pushed, props);
                }
            }
            Some(tgt) => {
                for (d, pm) in v {
                    match pm.as_ref().and_then(|pm| pm.get(&tgt)) {
                        None => {
                            let pushed = self.combine(restrict(*d, Some(tgt)), flow);
                            out.insert(pushed, None);
                        }
                        Some(set) => {
                            for x in set.iter().flatten() {
                                let pushed = self.combine(*x, flow);
                                out.insert(pushed, None);
                            }
                        }
                    }
                }
            }
        }
        out
    }

    /// `_propagate_flows_to_vec`.
    fn propagate_to_vec(
        &mut self,
        flows: &BTreeSet<Path>,
        vec: &Vector,
        assign: bool,
    ) -> Option<Vector> {
        let mut accum: Option<Vector> = None;
        for &head in flows {
            let tail = self.fv(head.influencer, true);
            let new = self.push_via_flow(&tail, head, vec, assign);
            accum = Some(self.add_vector(&new, accum.as_ref()));
        }
        accum
    }

    /// `BranchState.propagate_flows` for a statement.
    fn propagate(
        &mut self,
        influenced: &str,
        influencer: &str,
        element: Option<&str>,
        comment: &str,
        line: usize,
        assign: bool,
    ) -> Result<(), Abort> {
        if influencer == LITERAL {
            return Ok(());
        }
        let (influenced, influencer) = (self.sym(influenced), self.sym(influencer));
        let element = element.map(|e| self.sym(e));
        let flow = self.stmt_path(influenced, influencer, element, comment, line);
        let mut heads = BTreeSet::from([flow]);
        if let Some(fm) = self.formulas.get(&flow.influencer) {
            if flow.influencer_prop.is_some() {
                // `assert stmt_end_member is None`
                return Err(Abort);
            }
            let fm: Vec<Path> = fm.iter().copied().collect();
            heads = fm.into_iter().map(|x| self.combine(x, flow)).collect();
        }
        let tgt = self.vector(flow.influenced, false);
        let accum = match self.propagate_to_vec(&heads, &tgt, assign) {
            Some(v) => Rc::new(v),
            None => self.vector(flow.influenced, false),
        };
        self.map.insert(flow.influenced, accum);
        Ok(())
    }

    /// `get_flows_from_sources`: true if a path from `sources` reaches the
    /// variable `var` (through property `only`, if given).
    fn tainted(&mut self, var: &str, sources: &HashSet<Sym>, only: Option<&str>) -> bool {
        let var = self.sym(var);
        let only = only.map(|o| self.sym(o));
        let (parent, member) = self.resolve(var);
        let tgt = self.fv(parent, false);
        let vec = match self.formulas.get(&parent) {
            Some(f) => {
                let f = f.clone();
                match self.propagate_to_vec(&f, &tgt, true) {
                    Some(v) => Rc::new(v),
                    None => return false,
                }
            }
            None => self.vector(parent, false),
        };
        self.flows_by_prop(&vec, member).into_iter().any(|p| {
            sources.contains(&self.origin(p)) && only.is_none_or(|o| p.influencer_prop == Some(o))
        })
    }

    // --- Wiring (`wire.py`) ---

    fn wire_store(
        &mut self,
        influencer: &str,
        influenced: &str,
        el_name: &str,
        elem: Node,
        comment: &str,
    ) -> Result<(), Abort> {
        let line = self.line(elem);
        self.propagate(influenced, influencer, Some(el_name), comment, line, true)
    }

    fn wire(&mut self, elem: Node<'f, 'a>) -> Result<(), Abort> {
        let t = tag(elem);
        // Unnamed elements (the start) wire nothing.
        let Some(el_name) = name(elem) else {
            return Ok(());
        };
        match t {
            "actionCalls" if auto_store(elem) != Some(true) => self.wire_outputs(elem, el_name)?,
            "apexPluginCalls" => self.wire_outputs(elem, el_name)?,
            "assignments" => {
                for item in children(elem, "assignmentItems") {
                    let (mut to, mut line, mut op, mut from) = (None, None, None, None);
                    for c in item.children().filter(|c| c.is_element()) {
                        match tag(c) {
                            "assignToReference" => {
                                to = c.text();
                                line = Some(self.line(c));
                            }
                            "operator" => op = c.text(),
                            "value" => {
                                from = c.children().find(|x| x.is_element()).and_then(|x| {
                                    if tag(x) == "elementReference" {
                                        x.text()
                                    } else {
                                        Some(LITERAL)
                                    }
                                });
                            }
                            _ => {}
                        }
                    }
                    if let (Some(to), Some(line), Some(op), Some(from)) = (to, line, op, from) {
                        let (to, from) = (to.to_string(), from.to_string());
                        let assign = op == "Assign";
                        self.propagate(
                            &to,
                            &from,
                            Some(el_name),
                            "Variable Assignment",
                            line,
                            assign,
                        )?;
                    }
                }
            }
            "collectionProcessors" => {
                let mut st = children(elem, "elementSubtype");
                if let (Some(s), None) = (st.next(), st.next())
                    && s.text() == Some("FilterCollectionProcessor")
                {
                    let c = child(elem, "collectionReference").ok_or(Abort)?;
                    let from = c.text().ok_or(Abort)?;
                    self.wire_store(from, el_name, el_name, c, "collection filter")?;
                }
            }
            "loops" => {
                let mut refs = children(elem, "collectionReference");
                if let (Some(r), None) = (refs.next(), refs.next()) {
                    let from = r.text().ok_or(Abort)?;
                    self.wire_store(from, el_name, el_name, elem, "assign to loop variable")?;
                }
            }
            "recordCreates" => {
                if let Some(to) = text_of(elem, "assignRecordIdToReference") {
                    self.wire_store(el_name, to, el_name, elem, "id from record Create")?;
                }
            }
            "recordLookups" => {
                for a in children(elem, "outputAssignments") {
                    if let (Some(to), Some(field)) =
                        (text_of(a, "assignToReference"), text_of(a, "field"))
                    {
                        let from = format!("{el_name}.{field}");
                        self.wire_store(&from, to, el_name, elem, "output of record Lookup")?;
                    }
                }
                if let Some(out) = text_of(elem, "outputReference") {
                    self.wire_store(out, el_name, el_name, elem, "output of record Lookup")?;
                }
            }
            "screens" => self.wire_screen(elem, el_name)?,
            "transforms" => {
                let mut seen = BTreeSet::new();
                for (out, vars) in transform_influencers(elem).unwrap_or_default() {
                    for v in vars {
                        seen.insert((out.clone(), v));
                    }
                }
                for (out, from) in seen {
                    let to = match out {
                        None => el_name.to_string(),
                        Some(o) => format!("{el_name}.{o}"),
                    };
                    self.wire_store(&from, &to, el_name, elem, "influence via transform element")?;
                }
            }
            "waits" => {
                for ev in children(elem, "waitEvents") {
                    let Some(ev_name) = name(ev) else { continue };
                    for p in children(ev, "outputParameters") {
                        if let (Some(to), Some(n)) =
                            (text_of(p, "assignToReference"), text_of(p, "name"))
                        {
                            let from = format!("{ev_name}.{n}");
                            self.wire_store(&from, to, ev_name, ev, "event fired by wait element")?;
                        }
                    }
                }
            }
            _ => {}
        }
        Ok(())
    }

    /// `wire_apex_plugin_calls`: each output parameter into its variable.
    fn wire_outputs(&mut self, elem: Node, el_name: &str) -> Result<(), Abort> {
        for p in children(elem, "outputParameters") {
            if let (Some(to), Some(n)) = (text_of(p, "assignToReference"), text_of(p, "name")) {
                let from = format!("{el_name}.{n}");
                self.wire_store(&from, to, el_name, elem, "action output value")?;
            }
        }
        Ok(())
    }

    fn wire_screen(&mut self, elem: Node, el_name: &str) -> Result<(), Abort> {
        // An action without a name fails an assertion.
        if children(elem, "actions").any(|a| name(a).is_none()) {
            return Err(Abort);
        }
        for fld in descendants(elem, "fields") {
            let Some(ft) = text_of(fld, "fieldType") else {
                continue;
            };
            if ft == "ObjectProvided"
                && let Some(r) = text_of(fld, "objectFieldReference")
            {
                let rs = self.sym(r);
                let (_, member) = self.resolve(rs);
                let member = member.map_or("None".to_string(), |m| self.strs[m as usize].clone());
                let from = format!("{el_name}.{member}");
                self.wire_store(&from, r, el_name, elem, "assignment to object from screen")?;
            }
            let Some(fname) = text_of(fld, "name") else {
                continue;
            };
            if let Some(p) = child(fld, "outputParameters")
                && let (Some(to), Some(n)) = (text_of(p, "assignToReference"), text_of(p, "name"))
            {
                let from = format!("{fname}.{n}");
                self.wire_store(&from, to, fname, fld, "output form screen field")?;
            }
        }
        Ok(())
    }

    // --- Queries ---

    fn query(&mut self, elem: Node<'f, 'a>, found: &mut Vec<(u8, Node<'f, 'a>)>) {
        let t = tag(elem);
        if self.mode != RunMode::Other && DB_TAGS.contains(&t) {
            let mut filters = field_values(elem, "filters");
            let mut inputs = field_values(elem, "inputAssignments");
            let el_name = name(elem).unwrap_or("*");
            let mut bulk = children(elem, "inputReference");
            if let (Some(b), None) = (bulk.next(), bulk.next())
                && let Some(var) = b.text()
            {
                if matches!(t, "recordLookups" | "recordDeletes") {
                    filters.push((el_name, None, var));
                } else {
                    inputs.push((el_name, None, var));
                }
            }
            let sources = std::mem::take(&mut self.sources);
            if filters
                .iter()
                .chain(&inputs)
                .any(|&(_, _, var)| self.tainted(var, &sources, None))
            {
                let q = if self.mode == RunMode::WithSharing {
                    0
                } else {
                    1
                };
                found.push((q, elem));
            }
            self.sources = sources;
        }
        if t == "recordUpdates"
            && let Some((obj, sources)) = self.same_record.take()
        {
            if self.updates_record(elem, obj, &sources) {
                found.push((2, elem));
            }
            self.same_record = Some((obj, sources));
        }
    }

    /// `SameRecordUpdate`: the update selects the trigger record by `Id`.
    fn updates_record(&mut self, elem: Node, obj: &str, sources: &HashSet<Sym>) -> bool {
        if let Some(o) = child(elem, "object")
            && o.text() != Some(obj)
        {
            return false;
        }
        for (field, op, var) in field_values(elem, "filters") {
            if field.to_lowercase() == "id" {
                // `op.lower()` raises on a missing operator, ending the query.
                let Some(op) = op else { return false };
                if op.to_lowercase() == "equalto" && self.tainted(var, sources, Some("Id")) {
                    return true;
                }
            }
        }
        let mut bulk = children(elem, "inputReference");
        if let (Some(b), None) = (bulk.next(), bulk.next()) {
            let var = format!("{}.Id", b.text().unwrap_or("None"));
            return self.tainted(&var, sources, Some("Id"));
        }
        false
    }
}

/// `_merge_override`.
fn merge_override(
    d: Path,
    first: &Option<Overrides>,
    second: &Option<Overrides>,
) -> Option<Overrides> {
    if first.is_none() && second.is_none() {
        return None;
    }
    let mut keys: BTreeSet<Sym> = BTreeSet::new();
    keys.extend(first.iter().flat_map(|m| m.keys()));
    keys.extend(second.iter().flat_map(|m| m.keys()));
    let mut out = Overrides::new();
    for k in keys {
        let induced = || BTreeSet::from([restrict(d, Some(k))]);
        let get = |m: &Option<Overrides>| m.as_ref().and_then(|m| m.get(&k).cloned().flatten());
        let mut s = get(first).unwrap_or_else(induced);
        s.extend(get(second).unwrap_or_else(induced));
        out.insert(k, Some(s));
    }
    Some(out)
}

/// `_assign_or_add_property_flows`.
fn assign_or_add(v: &Vector, flows: &BTreeSet<Path>, assign: bool) -> Vector {
    if flows.is_empty() {
        return v.clone();
    }
    let mut out = v.clone();
    for &flow in flows {
        let Some(prop) = flow.influenced_prop else {
            continue;
        };
        for (d, pm) in v {
            let has = pm.as_ref().is_some_and(|m| m.contains_key(&prop));
            if !has {
                // `_safe_add`
                let to_add = if assign {
                    BTreeSet::from([flow])
                } else {
                    BTreeSet::from([flow, restrict(*d, Some(prop))])
                };
                let entry = out.get_mut(d).expect("copied");
                match entry {
                    None => *entry = Some(Overrides::from([(prop, Some(to_add))])),
                    Some(m) => match m.get_mut(&prop) {
                        Some(Some(s)) => {
                            s.insert(flow);
                        }
                        _ => {
                            m.insert(prop, Some(to_add));
                        }
                    },
                }
            } else if let Some(Some(m)) = out.get_mut(d) {
                if assign {
                    m.insert(prop, Some(BTreeSet::from([flow])));
                } else if let Some(Some(s)) = m.get_mut(&prop) {
                    s.insert(flow);
                }
            }
        }
    }
    out
}

// --- Expressions (`expression_parser.py`, `parse_utils.py`) ---

/// Merge-field references: the text after each `{!` up to `}`.
fn extract(txt: &str) -> Vec<String> {
    let mut out = BTreeSet::new();
    let mut rest = txt;
    while let Some(i) = rest.find("{!") {
        let after = &rest[i + 2..];
        let end = after.find('}').unwrap_or(after.len());
        out.insert(after[..end].to_string());
        rest = &after[end..];
    }
    out.into_iter().collect()
}

/// `re.sub('<[^>]*>', '', text)`.
fn strip_tags(t: &str) -> String {
    let mut out = String::with_capacity(t.len());
    let mut rest = t;
    while let Some(i) = rest.find('<') {
        out.push_str(&rest[..i]);
        match rest[i..].find('>') {
            Some(j) => rest = &rest[i + j + 1..],
            None => {
                rest = &rest[i..];
                break;
            }
        }
    }
    out.push_str(rest);
    out
}

const ALWAYS_SKIP: &[&str] = &[
    "ACOS",
    "ADDMONTHS",
    "AND",
    "ASCII",
    "ASIN",
    "ATAN",
    "ATAN2",
    "BEGINS",
    "CHR",
    "CONTAINS",
    "COS",
    "CURRENCYRATE",
    "DATE",
    "DAY",
    "DAYOFYEAR",
    "DISTANCE",
    "EXP",
    "FIND",
    "FORMATDURATION",
    "FROMUNIXTIME",
    "GEOLOCATION",
    "INCLUDES",
    "ISBLANK",
    "ISCHANGED",
    "ISNULL",
    "ISNUMBER",
    "ISOWEEK",
    "ISOYEAR",
    "ISPICKVAL",
    "LEN",
    "LN",
    "LOG",
    "MONTH",
    "NOT",
    "OR",
    "PICKLISTCOUNT",
    "SIN",
    "SQRT",
    "TAN",
    "WEEKDAY",
    "YEAR",
];
const ALWAYS_PROPAGATE: &[&str] = &[
    "ABS",
    "CASESAFEID",
    "CEILING",
    "DATETIMEVALUE",
    "DATEVALUE",
    "FLOOR",
    "HTMLENCODE",
    "HYPERLINK",
    "INITCAP",
    "JSENCODE",
    "JSINHTMLENCODE",
    "LOWER",
    "MAX",
    "MCEILING",
    "MFLOOR",
    "MIN",
    "NULLVALUE",
    "PREDICT",
    "PRIORVALUE",
    "REGEX",
    "REVERSE",
    "TEXT",
    "TRIM",
    "UNIXTIMESTAMP",
    "UPPER",
    "URLENCODE",
    "VALUE",
];

/// `_should_propagate_by_arg`: whether argument `n` of `func` flows into
/// its result.
fn propagates(func: Option<&str>, n: usize, last: bool) -> bool {
    let Some(f) = func else { return true };
    if ALWAYS_PROPAGATE.contains(&f) {
        return true;
    }
    if ALWAYS_SKIP.contains(&f) {
        return false;
    }
    match f {
        "BLANKVALUE" | "IF" => n > 1,
        "CASE" => n != 1 && (last || n % 2 != 0),
        "LEFT" | "MID" | "MOD" | "RIGHT" | "ROUND" | "TRUNC" => n == 1,
        "LPAD" | "RPAD" | "SUBSTITUTE" => n == 1 || n == 3,
        "URLFOR" => n == 2 || n == 3,
        "LINKTO" => n == 3 || n == 4,
        _ => true,
    }
}

/// A function call being parsed (`Context`).
#[derive(Default)]
struct Call {
    pos: usize,
    start: usize,
    current: Vec<String>,
    func: Option<String>,
    arg: usize,
    prev: Vec<String>,
}

fn segment(e: &[char], from: usize, to: usize) -> String {
    if from >= to {
        String::new()
    } else {
        e[from..to].iter().collect()
    }
}

/// `_handle_argument_end`.
fn arg_end(c: &mut Call, e: &[char], is_comma: bool) {
    if propagates(c.func.as_deref(), c.arg, !is_comma) {
        let mut prev = std::mem::take(&mut c.current);
        prev.append(&mut c.prev);
        prev.push(segment(e, c.start, c.pos));
        c.prev = prev;
    }
    c.current.clear();
    c.start = c.pos + 1;
}

/// `_parse_function`: scans `c` on; returns a call it entered, if any.
fn parse_call(c: &mut Call, e: &[char]) -> Option<Call> {
    if c.pos + 1 == e.len() {
        let mut cur = std::mem::take(&mut c.current);
        c.prev.append(&mut cur);
        return None;
    }
    let from = c.pos;
    let n = e.len().saturating_sub(from);
    let mut empty_call = false;
    for i in 0..n {
        let x = e[from + i];
        let is_last = i == n - 1;
        if i > 0 {
            c.pos += 1;
        }
        if empty_call {
            empty_call = false;
            continue;
        }
        match x {
            '(' | '[' => {
                if is_last {
                    arg_end(c, e, false);
                    return None;
                }
                if e[from + i + 1] == ')' {
                    empty_call = true;
                    continue;
                }
                // `_handle_open_paren`
                let seg = segment(e, c.start, c.pos);
                let fname: String = if x == '[' {
                    String::new()
                } else {
                    // `[A-Z2]*$`: the longest such suffix.
                    let k = seg
                        .chars()
                        .rev()
                        .take_while(|ch| ch.is_ascii_uppercase() || *ch == '2')
                        .count();
                    seg.chars().skip(seg.chars().count() - k).collect()
                };
                // Flow Scanner also caches whether the function always or
                // never propagates; `propagates` checks that itself.
                let func = (!fname.is_empty()).then_some(fname);
                c.current.push(seg);
                c.start = c.pos;
                let next = c.pos + 1;
                return Some(Call {
                    pos: next,
                    start: next,
                    func,
                    arg: 1,
                    ..Call::default()
                });
            }
            ')' | ']' => {
                arg_end(c, e, false);
                return None;
            }
            ',' => {
                arg_end(c, e, true);
                if is_last {
                    return None;
                }
                c.arg += 1;
            }
            _ => {
                if is_last {
                    arg_end(c, e, false);
                    return None;
                }
            }
        }
    }
    None
}

/// `expression_parser.parse_expression`: the variables whose values flow
/// into a formula's value (not those only tested by `IF`, `ISBLANK`, ...).
fn parse_expression(expression: &str) -> Vec<String> {
    let e: Vec<char> = expression.chars().filter(|c| !c.is_whitespace()).collect();
    if e.len() < 4 {
        return vec![];
    }
    if !e.contains(&'(') {
        return extract(&e.iter().collect::<String>());
    }
    let mut stack: Vec<Call> = Vec::new();
    // Outside any call every argument propagates, so its number is unused.
    let mut cur = Call::default();
    let mut steps = 0;
    while steps < 1000 {
        steps += 1;
        match parse_call(&mut cur, &e) {
            Some(child) => {
                stack.push(cur);
                cur = child;
            }
            None => match stack.pop() {
                None => break,
                Some(mut parent) => {
                    // `_update_parent_context`
                    parent.current.append(&mut cur.prev);
                    parent.pos = if cur.pos + 1 == e.len() {
                        cur.pos
                    } else {
                        cur.pos + 1
                    };
                    parent.start = parent.pos;
                    cur = parent;
                }
            },
        }
    }
    if steps == 1000 {
        return extract(expression);
    }
    let mut out = BTreeSet::new();
    for s in cur.prev.iter().chain(&cur.current) {
        out.extend(extract(s));
    }
    out.into_iter().collect()
}

/// `parse_utils.parse_expression`: every merge field (no dedup needed here).
fn merge_fields(s: &str) -> Vec<String> {
    extract(s)
}

/// `get_vars_from_value` results: the variables per kind of value.
type ValueVars = BTreeMap<String, Vec<String>>;

/// `get_vars_from_value`: the variables a `<value>` element refers to, by
/// the kind of value.
fn vars_from_value(el: Option<Node>) -> Option<ValueVars> {
    let el = el?;
    for c in el.children().filter(|c| c.is_element()) {
        if tag(c) == "collectionElements" {
            for x in c.children().filter(|x| x.is_element()) {
                if let Some(r) = val_child(x, c) {
                    return Some(r);
                }
            }
            return None;
        }
        if let Some(r) = val_child(c, el) {
            return Some(r);
        }
    }
    None
}

/// `_process_val_child`.
fn val_child(el: Node, parent: Node) -> Option<ValueVars> {
    let raw = el.text().filter(|s| !s.is_empty())?;
    let data = raw.replace("[$EachItem]", "");
    if data.is_empty() {
        return None;
    }
    let one = |k: &str, v: Vec<String>| Some(BTreeMap::from([(k.to_string(), v)]));
    let t = tag(el);
    match t {
        "elementReference" => one(t, vec![data]),
        "stringValue" | "formulaExpression" => {
            let v = merge_fields(&data);
            if v.is_empty() { None } else { one(t, v) }
        }
        "transformValueReference" => one(t, vec![data]),
        "complexValue" => {
            let ty = text_of(parent, "complexValueType")?;
            let lower = ty.to_ascii_lowercase();
            if ![
                "resourcedescriptor",
                "resourceannotationmap",
                "fieldreference",
                "complexobjectfielddetails",
                "joindefinition",
            ]
            .contains(&lower.as_str())
            {
                return None;
            }
            let j: serde_json::Value = serde_json::from_str(&data).ok()?;
            let get = |k: &str| j.get(k);
            let strs = |v: Option<&serde_json::Value>| -> Option<Vec<String>> {
                v?.as_array()?
                    .iter()
                    .map(|x| x.as_str().map(str::to_string))
                    .collect()
            };
            match ty {
                "FieldReference" => {
                    let refs = strs(get("fieldReferences")).unwrap_or_default();
                    let er = get("elementReference")
                        .and_then(|v| v.as_str())
                        .unwrap_or("");
                    if refs.is_empty() && er.is_empty() {
                        None
                    } else if refs.is_empty() {
                        one("complexValue.FieldReference", vec![er.to_string()])
                    } else {
                        one(
                            "complexValue.FieldReference",
                            refs.iter().map(|f| format!("{er}.{f}")).collect(),
                        )
                    }
                }
                "JoinDefinition" => {
                    let s = |k: &str| {
                        get(k)
                            .and_then(|v| v.as_str())
                            .unwrap_or("None")
                            .to_string()
                    };
                    let (l, r) = (s("leftElementReference"), s("rightElementReference"));
                    let pre = |p: &str, k: &str| -> Option<Vec<String>> {
                        Some(strs(get(k))?.iter().map(|x| format!("{p}.{x}")).collect())
                    };
                    let p = "complexValueType.JoinDefinition.";
                    Some(BTreeMap::from([
                        (format!("{p}leftJoinKeys"), pre(&l, "leftJoinKeys")?),
                        (format!("{p}rightJoinKeys"), pre(&r, "rightJoinKeys")?),
                        (
                            format!("{p}leftSelectedFields"),
                            pre(&l, "leftSelectedFields").unwrap_or_default(),
                        ),
                        (
                            format!("{p}rightSelectedFields"),
                            pre(&r, "rightSelectedFields").unwrap_or_default(),
                        ),
                        (format!("{p}leftElementReference"), vec![l.clone()]),
                        (format!("{p}rightElementReference"), vec![r.clone()]),
                    ]))
                }
                "ResourceDescriptor" | "ResourceAnnotationMap" => {
                    let k = if ty == "ResourceDescriptor" {
                        "resourceTemplate"
                    } else {
                        "name"
                    };
                    let v = merge_fields(get(k).and_then(|v| v.as_str()).unwrap_or(""));
                    if v.is_empty() {
                        None
                    } else {
                        one(&format!("complexValue.{ty}"), v)
                    }
                }
                _ => None,
            }
        }
        "apexValue" | "sobjectValue" => {
            let j: serde_json::Value = serde_json::from_str(&data).ok()?;
            let mut out = Vec::new();
            json_strings(&j, &mut out);
            if out.is_empty() { None } else { one(t, out) }
        }
        _ => None,
    }
}

/// `recursive_parse`: merge fields in every string of a JSON value.
fn json_strings(v: &serde_json::Value, out: &mut Vec<String>) {
    match v {
        serde_json::Value::Object(m) => m.values().for_each(|x| json_strings(x, out)),
        serde_json::Value::Array(a) => a.iter().for_each(|x| json_strings(x, out)),
        serde_json::Value::String(s) => out.extend(merge_fields(s)),
        _ => {}
    }
}

/// `get_transform_influencers`: `(output field, variables)` per value
/// action, or `None` where Flow Scanner's parse fails.
fn transform_influencers(el: Node) -> Option<Vec<(Option<String>, Vec<String>)>> {
    let values: Vec<_> = children(el, "transformValues").collect();
    if values.is_empty() {
        return None;
    }
    let mut out = Vec::new();
    // The join definition is `None` when it fails to parse; only a Map that
    // reads the joined tables then fails.
    let mut join: Option<(String, Option<ValueVars>)> = None;
    for v in &values {
        if let Some(name) = text_of(*v, "transformValueName") {
            let acts: Vec<_> = children(*v, "transformValueActions").collect();
            let [a] = &acts[..] else { return None };
            if text_of(*a, "transformType") != Some("InnerJoin") {
                return None;
            }
            let val = child(*a, "inputParameters").and_then(|p| child(p, "value"));
            join = Some((name.to_string(), vars_from_value(val)));
            break;
        }
    }
    for v in &values {
        for a in children(*v, "transformValueActions") {
            let out_api = text_of(a, "outputFieldApiName").map(str::to_string);
            match text_of(a, "transformType") {
                Some("Map") => {
                    let res = vars_from_value(Some(child(a, "value")?));
                    let Some(res) = res else { continue };
                    if let Some(tv) = res.get("transformValueReference") {
                        let (jn, jd) = join.as_ref()?;
                        let jd = jd.as_ref()?;
                        let p = "complexValueType.JoinDefinition.";
                        let left = jd.get(&format!("{p}leftElementReference"))?.first()?;
                        let right = jd.get(&format!("{p}rightElementReference"))?.first()?;
                        let fixed = tv
                            .first()?
                            .replace(&format!("{jn}.LeftTable"), left)
                            .replace(&format!("{jn}.RightTable"), right);
                        out.push((out_api, vec![fixed]));
                    } else {
                        out.push((out_api, res.into_values().flatten().collect()));
                    }
                }
                Some(t @ ("Sum" | "Count")) => {
                    let (mut top, mut field) = (None, None);
                    let mut done = None;
                    for p in children(a, "inputParameters") {
                        match text_of(p, "name") {
                            Some("aggregationField") => {
                                let sv = child(p, "value").and_then(|v| child(v, "stringValue"))?;
                                field = sv.text();
                            }
                            Some("aggregationValues") => {
                                let er =
                                    child(p, "value").and_then(|v| child(v, "elementReference"))?;
                                top = er.text();
                            }
                            Some("aggregationFieldReference") => {
                                let r = vars_from_value(child(p, "value"))?;
                                done = Some(r.get("complexValue.FieldReference")?.clone());
                                break;
                            }
                            _ => {}
                        }
                    }
                    let _ = t;
                    match done {
                        Some(vars) => out.push((out_api, vars)),
                        None => {
                            let top = top?;
                            let v = match field {
                                None => top.to_string(),
                                Some(f) => format!("{top}.{f}"),
                            };
                            out.push((out_api, vec![v]));
                        }
                    }
                }
                _ => {}
            }
        }
    }
    Some(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn expressions_keep_only_values_that_flow() {
        let mut v = parse_expression("IF(ISBLANK({!a}), {!b}, {!c})");
        v.sort();
        assert_eq!(v, ["b", "c"]);
        assert_eq!(parse_expression("LEN({!a})"), Vec::<String>::new());
        assert_eq!(parse_expression("UPPER({!a})&{!b}"), ["a", "b"]);
        assert_eq!(parse_expression("{!a}"), ["a"]);
        assert_eq!(parse_expression("x"), Vec::<String>::new());
        assert_eq!(extract("{!a}{!b"), ["a", "b"]);
        assert_eq!(strip_tags("<p>{!a}</p>"), "{!a}");
    }

    #[test]
    fn expressions_match_flow_scanner() {
        // Results from Flow Scanner's `parse_expression`, including how it
        // reads malformed calls.
        assert_eq!(parse_expression("LEN({!b}, MID(x))"), Vec::<String>::new());
        assert_eq!(parse_expression("AND(TEXT({!a}))"), ["a"]);
        assert_eq!(parse_expression("{!}+LEFT()"), Vec::<String>::new());
        assert_eq!(
            parse_expression("URLFOR(UPPER())+ATAN2({!a}[x][{!e}]"),
            ["a", "e"]
        );
        // It gives up after 1000 steps and keeps every merge field.
        let calls = |n| vec!["LEN({!a})"; n].join("&");
        assert_eq!(parse_expression(&calls(499)), Vec::<String>::new());
        assert_eq!(parse_expression(&calls(500)), ["a"]);
    }
}
