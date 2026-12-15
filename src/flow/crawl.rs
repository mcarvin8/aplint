//! Code Analyzer Flow Scanner's control-flow graph and crawl, ported from its
//! Python (`flow_scanner/control_flow.py`, `public/parse_utils.py`) so that the
//! rules built on them report what Flow Scanner reports.
//!
//! The graph is a set of segments: runs of elements where each element has a
//! single connector leading to an element with a single inbound connector. The
//! crawl walks segments depth first from the start element, carrying a stack
//! of the loops and fault paths it is inside, and stops a branch when it would
//! repeat a cycle or after 20 visits to a segment.

use super::{Flow, Node, children, name, tag};
use std::collections::{HashMap, HashSet};
use std::hash::{Hash, Hasher};
use std::rc::Rc;

/// Elements that take part in control flow (Flow Scanner's `CTRL_FLOW_ELEM`).
pub const CTRL_FLOW_ELEM: &[&str] = &[
    "actionCalls",
    "apexPluginCalls",
    "assignments",
    "collectionProcessors",
    "customErrors",
    "decisions",
    "ends",
    "loops",
    "orchestratedStages",
    "recordLookups",
    "recordCreates",
    "recordDeletes",
    "recordRollbacks",
    "recordUpdates",
    "screens",
    "subflows",
    "transforms",
    "waits",
];

/// Connector tags, in the order Flow Scanner collects them.
const CONN_LIST: &[&str] = &[
    "connector",
    "defaultConnector",
    "nextValueConnector",
    "faultConnector",
    "noMoreValuesConnector",
    "timeoutConnector",
];

/// Most times the crawl enters one segment.
const MAX_VISITS_PER_SEGMENT: usize = 20;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ConnKind {
    Other,
    Goto,
    /// A loop's next value connector.
    Loop,
    /// A fault or timeout connector.
    Exception,
}

/// A connector of an element.
#[derive(Debug, Clone, Copy)]
pub struct Conn<'f> {
    /// The connector's tag, e.g. `noMoreValuesConnector`.
    pub tag: &'static str,
    /// The target element's name; `None` for an empty `<targetReference/>`.
    pub target: Option<&'f str>,
    pub kind: ConnKind,
}

/// The start element: the only `<start>`, else the only
/// `<startElementReference>`.
pub fn start_element<'f, 'a>(flow: &'f Flow<'a>) -> Option<Node<'f, 'a>> {
    ["start", "startElementReference"].iter().find_map(|&t| {
        let mut it = children(flow.root(), t);
        match (it.next(), it.next()) {
            (Some(n), None) => Some(n),
            _ => None,
        }
    })
}

/// Flow Scanner's element name: `<name>`, or `*` for the start element.
fn label<'f>(n: Node<'f, '_>) -> Option<&'f str> {
    match name(n) {
        Some(s) => Some(s),
        None if matches!(tag(n), "start" | "startElementReference") => Some("*"),
        None => None,
    }
}

/// Where `el`'s connectors lead (Flow Scanner's `get_conn_target_map`): each
/// connector element anywhere under `el` with a `<targetReference>` child,
/// keeping the first connector to each target.
pub fn connectors<'f>(el: Node<'f, '_>) -> Vec<Conn<'f>> {
    if tag(el) == "startElementReference" {
        return match el.text() {
            Some(t) if !t.is_empty() => vec![Conn {
                tag: "startElementReference",
                target: Some(t),
                kind: ConnKind::Other,
            }],
            _ => vec![],
        };
    }
    // Connector elements by their tag's place in CONN_LIST, then document
    // order: one pass instead of one per tag.
    let mut found: Vec<(usize, Node<'f, '_>)> = el
        .descendants()
        .skip(1)
        .filter_map(|x| Some((CONN_LIST.iter().position(|&c| c == tag(x))?, x)))
        .collect();
    found.sort_by_key(|&(rank, _)| rank);
    let mut out: Vec<Conn<'f>> = Vec::new();
    for (rank, x) in found {
        let ct = CONN_LIST[rank];
        {
            let Some(tr) = children(x, "targetReference").next() else {
                continue;
            };
            let target = tr.text();
            if out.iter().any(|c| c.target == target) {
                continue;
            }
            let kind = if is_goto(x) {
                ConnKind::Goto
            } else if ct == "nextValueConnector" {
                ConnKind::Loop
            } else if matches!(ct, "faultConnector" | "timeoutConnector") {
                ConnKind::Exception
            } else {
                ConnKind::Other
            };
            out.push(Conn {
                tag: ct,
                target,
                kind,
            });
        }
    }
    out
}

/// True if the connector's first child is `<isGoTo>true</isGoTo>`.
fn is_goto(conn: Node) -> bool {
    conn.children()
        .find(|c| c.is_element())
        .is_some_and(|c| tag(c) == "isGoTo" && c.text() == Some("true"))
}

/// A connector between segments.
#[derive(Debug, Clone, Copy)]
struct Jump<'f> {
    src: Option<&'f str>,
    target: Option<&'f str>,
    is_loop: bool,
    is_no_more_values: bool,
    is_fault: bool,
}

/// An element's outbound jumps, and whether it can end the flow.
fn jumps_and_terminal<'f>(el: Node<'f, '_>) -> (Vec<Jump<'f>>, bool) {
    let src = label(el);
    let conns = connectors(el);
    if conns.is_empty() {
        return (vec![], true);
    }
    let mut jumps: Vec<Jump<'f>> = Vec::new();
    if tag(el).ends_with("loops") {
        let mut no_more_seen = false;
        for c in &conns {
            let no_more = c.tag == "noMoreValuesConnector";
            no_more_seen |= no_more;
            jumps.push(Jump {
                src,
                target: c.target,
                is_loop: !no_more,
                is_no_more_values: no_more,
                is_fault: false,
            });
        }
        // Loop jumps first (a stable sort).
        jumps.sort_by_key(|j| !j.is_loop);
        return (jumps, !no_more_seen);
    }
    for c in &conns {
        jumps.push(Jump {
            src,
            target: c.target,
            is_loop: false,
            is_no_more_values: false,
            is_fault: c.kind == ConnKind::Exception,
        });
    }
    let terminal = if tag(el) == "decisions" {
        !conns.iter().any(|c| c.tag == "defaultConnector")
    } else {
        conns.len() == 1 && conns[0].kind == ConnKind::Exception
    };
    (jumps, terminal)
}

/// A run of elements entered only at its first element.
#[derive(Debug)]
pub struct Segment<'f> {
    label: Option<&'f str>,
    /// `(name, tag)` of each element, in order.
    pub traversed: Vec<(Option<&'f str>, &'f str)>,
    jumps: Vec<Jump<'f>>,
    is_multiple_inbound: bool,
    /// The segment may end the flow (its last element is terminal).
    pub is_terminal: bool,
}

/// A flow's control-flow graph.
pub struct Graph<'f, 'a> {
    flow: &'f Flow<'a>,
    start: Node<'f, 'a>,
    /// First named element for each name (Flow Scanner's `get_by_name`).
    by_name: HashMap<&'f str, Node<'f, 'a>>,
    /// Segments in the order they were built; the first starts at `start`.
    pub segments: Vec<Segment<'f>>,
}

impl<'f, 'a> Graph<'f, 'a> {
    /// Builds the graph, or `None` where Flow Scanner fails to (it then
    /// reports nothing for the flow).
    pub fn build(flow: &'f Flow<'a>) -> Option<Self> {
        let start = start_element(flow)?;
        let mut by_name = HashMap::new();
        for n in super::named_elements(flow) {
            if let Some(s) = name(n) {
                by_name.entry(s).or_insert(n);
            }
        }
        let mut g = Graph {
            flow,
            start,
            by_name,
            segments: Vec::new(),
        };
        let inbound = g.traversable_inbound();
        let mut visited: Vec<Option<&'f str>> = Vec::new();
        let mut to_visit = std::collections::VecDeque::from([start]);
        while let Some(el) = to_visit.pop_front() {
            let seg = g.segment(el, &inbound)?;
            if !visited.contains(&seg.label) {
                visited.push(seg.label);
            }
            for j in &seg.jumps {
                let Some(t) = g.get(j.target) else { continue };
                if !visited.contains(&j.target) && !to_visit.contains(&t) {
                    to_visit.push_back(t);
                }
            }
            g.segments.push(seg);
        }
        Some(g)
    }

    /// The element named `name` (`*` is the start element).
    pub fn get(&self, name: Option<&str>) -> Option<Node<'f, 'a>> {
        match name? {
            "*" => Some(self.start),
            s => self.by_name.get(s).copied(),
        }
    }

    /// Traversable elements: root children in [`CTRL_FLOW_ELEM`].
    pub fn traversable(&self) -> impl Iterator<Item = Node<'f, 'a>> {
        self.flow
            .root()
            .children()
            .filter(|n| CTRL_FLOW_ELEM.contains(&tag(*n)))
    }

    /// For each traversable element and the start, the elements whose
    /// connectors lead to it.
    fn traversable_inbound(&self) -> HashMap<Option<&'f str>, Vec<Option<&'f str>>> {
        let els: Vec<_> = self.traversable().chain([self.start]).collect();
        let mut inbound: HashMap<_, Vec<_>> = els.iter().map(|e| (label(*e), vec![])).collect();
        for el in &els {
            for c in connectors(*el) {
                if let Some(v) = inbound.get_mut(&c.target) {
                    v.push(label(*el));
                }
            }
        }
        inbound
    }

    fn segment(
        &self,
        first: Node<'f, 'a>,
        inbound: &HashMap<Option<&'f str>, Vec<Option<&'f str>>>,
    ) -> Option<Segment<'f>> {
        let seg_label = label(first);
        let is_multiple_inbound = inbound.get(&seg_label)?.len() > 1;
        let mut el = first;
        let mut traversed = vec![(seg_label, tag(el))];
        loop {
            let (jumps, terminal) = jumps_and_terminal(el);
            let next = (jumps.len() == 1 && tag(el) != "loops" && !terminal)
                .then(|| self.get(jumps[0].target))
                .flatten();
            if let Some(next) = next {
                let next_name = label(next);
                if inbound.get(&next_name).is_some_and(|v| v.len() == 1) {
                    if traversed.contains(&(next_name, tag(next))) {
                        return None;
                    }
                    el = next;
                    traversed.push((next_name, tag(next)));
                    continue;
                }
            }
            return Some(Segment {
                label: seg_label,
                traversed,
                jumps,
                is_multiple_inbound,
                is_terminal: terminal,
            });
        }
    }

    /// Names of the elements in some segment.
    pub fn reached(&self) -> HashSet<(Option<&'f str>, &'f str)> {
        self.segments
            .iter()
            .flat_map(|s| s.traversed.iter().copied())
            .collect()
    }

    /// Names of the elements reachable from the element named `from`,
    /// itself included (Flow Scanner's `get_traversable_descendants_of_elem`).
    pub fn descendants_of(&self, from: &'f str) -> HashSet<Option<&'f str>> {
        let mut visited = HashSet::from([Some(from)]);
        let mut work = vec![Some(from)];
        while let Some(cur) = work.pop() {
            let Some(el) = self.get(cur) else { continue };
            for c in connectors(el) {
                if visited.insert(c.target) {
                    work.push(c.target);
                }
            }
        }
        visited
    }

    /// Crawls the graph like Flow Scanner, calling `f` with each segment
    /// entered and the loop and fault context it was entered in (innermost
    /// last).
    pub fn crawl(&self, mut f: impl FnMut(&Segment<'f>, &[(Option<&'f str>, ConnKind)])) {
        self.crawl_visits(|seg, v| f(seg, &v.context));
    }

    /// Like [`Graph::crawl`], with the visitor that entered each segment.
    pub fn crawl_visits(&self, mut f: impl FnMut(&Segment<'f>, &Visit<'f>)) {
        let mut crawler = Crawler::new(self);
        crawler.run(&mut f);
    }
}

/// Segment and element names as numbers: 0 is "no name".
type Id = u32;

/// An immutable slice shared between visitors, with its hash computed once:
/// visitors are compared and hashed often, and their paths can be long.
#[derive(Debug)]
struct Shared<T> {
    items: Rc<[T]>,
    hash: u64,
}

impl<T: Hash> Shared<T> {
    fn new(items: Rc<[T]>) -> Self {
        use std::hash::{BuildHasher, BuildHasherDefault, DefaultHasher};
        let hash = BuildHasherDefault::<DefaultHasher>::default().hash_one(&*items);
        Shared { items, hash }
    }
}

impl<T> Clone for Shared<T> {
    fn clone(&self) -> Self {
        Shared {
            items: Rc::clone(&self.items),
            hash: self.hash,
        }
    }
}

impl<T: PartialEq> PartialEq for Shared<T> {
    fn eq(&self, other: &Self) -> bool {
        Rc::ptr_eq(&self.items, &other.items)
            || (self.hash == other.hash && self.items == other.items)
    }
}

impl<T: Eq> Eq for Shared<T> {}

impl<T> Hash for Shared<T> {
    fn hash<H: Hasher>(&self, state: &mut H) {
        state.write_u64(self.hash);
    }
}

/// The `(previous, current)` jumps into multiple-inbound segments on a path.
type Token = Option<Shared<(Option<Id>, Id)>>;

/// The visitor that entered a segment: Flow Scanner's `BranchVisitor`.
#[derive(Clone, PartialEq, Eq, Hash)]
pub struct Visit<'f> {
    current: Id,
    previous: Option<Id>,
    context: Vec<(Option<&'f str>, ConnKind)>,
    /// Labels of the segments on the path here.
    history: Shared<Id>,
    token: Token,
}

impl Visit<'_> {
    /// True if the segments on the path here are none or only the start's
    /// (Flow Scanner's `history == () or history == ('*',)`).
    pub fn at_root(&self) -> bool {
        // The start segment's label is the first id given out.
        matches!(*self.history.items, [] | [1])
    }

    /// True if `self` was sent on from the segment `prev` entered: its path
    /// is `prev`'s plus one segment.
    pub fn extends(&self, prev: &Visit) -> bool {
        let (new, old) = (&*self.history.items, &*prev.history.items);
        new.len() == old.len() + 1 && new.starts_with(old)
    }
}

struct Crawler<'g, 'f, 'a> {
    graph: &'g Graph<'f, 'a>,
    ids: HashMap<Option<&'f str>, Id>,
    /// Segment index by label id.
    by_label: HashMap<Id, usize>,
    /// Per segment: previous label -> tokens of visitors already sent on.
    seen_tokens: Vec<HashMap<Option<Id>, Vec<Token>>>,
}

impl<'g, 'f, 'a> Crawler<'g, 'f, 'a> {
    fn new(graph: &'g Graph<'f, 'a>) -> Self {
        let mut c = Crawler {
            graph,
            ids: HashMap::from([(None, 0)]),
            by_label: HashMap::new(),
            seen_tokens: graph.segments.iter().map(|_| HashMap::new()).collect(),
        };
        for (i, s) in graph.segments.iter().enumerate() {
            let id = c.id(s.label);
            // Later segments with the same label replace earlier ones, as in
            // Flow Scanner's segment map.
            c.by_label.insert(id, i);
        }
        c
    }

    fn id(&mut self, name: Option<&'f str>) -> Id {
        let next = self.ids.len() as Id;
        *self.ids.entry(name).or_insert(next)
    }

    fn run(&mut self, f: &mut impl FnMut(&Segment<'f>, &Visit<'f>)) {
        let start = self.id(label(self.graph.start));
        let mut visitor = Some(Visit {
            current: start,
            previous: None,
            context: vec![],
            history: Shared::new(Rc::from([])),
            token: None,
        });
        // Visitors waiting their turn, in order. A taken one leaves `None`
        // behind rather than shifting the rest.
        let mut worklist: Vec<Option<Visit<'f>>> = Vec::new();
        // The waiting visitors, for membership tests.
        let mut queued: HashSet<Visit<'f>> = HashSet::new();
        // No waiting visitor before `head`.
        let mut head = 0;
        // Every waiting visitor before `scan` is on a jump already taken;
        // jumps are never untaken, so a search for one that isn't can resume
        // there.
        let mut scan = 0;
        let mut counts: HashMap<Id, usize> = HashMap::new();
        let mut visited_jumps: HashSet<(Option<Id>, Id)> = HashSet::new();
        loop {
            let v = match visitor.take() {
                Some(v) => v,
                None if queued.is_empty() => break,
                None => {
                    while worklist[head].is_none() {
                        head += 1;
                    }
                    scan = scan.max(head);
                    // Prefer the first visitor on a jump not taken yet, else
                    // the first visitor.
                    let untaken = (scan..worklist.len()).find(|&i| {
                        worklist[i]
                            .as_ref()
                            .is_some_and(|v| !visited_jumps.contains(&(v.previous, v.current)))
                    });
                    let i = match untaken {
                        Some(i) => {
                            scan = i;
                            i
                        }
                        None => {
                            // None of the rest is on an untaken jump.
                            scan = worklist.len();
                            head
                        }
                    };
                    let v = worklist[i].take().expect("a waiting visitor");
                    queued.remove(&v);
                    v
                }
            };
            visited_jumps.insert((v.previous, v.current));
            let Some(&seg) = self.by_label.get(&v.current) else {
                continue;
            };
            let count = counts.entry(v.current).or_insert(0);
            *count += 1;
            if *count > MAX_VISITS_PER_SEGMENT {
                continue;
            }
            f(&self.graph.segments[seg], &v);
            let mut next = self.accept(seg, v).into_iter();
            visitor = next.next();
            for n in next {
                if !queued.contains(&n) {
                    queued.insert(n.clone());
                    worklist.push(Some(n));
                }
            }
        }
    }

    /// The visitors leaving segment `seg`, or none if `v` repeats a path
    /// already taken or a cycle.
    fn accept(&mut self, seg: usize, v: Visit<'f>) -> Vec<Visit<'f>> {
        let segment = &self.graph.segments[seg];
        if segment.jumps.is_empty() {
            return vec![];
        }
        let seen = self.seen_tokens[seg].entry(v.previous).or_default();
        if seen.contains(&v.token) {
            return vec![];
        }
        let label = self.ids[&segment.label];
        let (count, cycle_len) = find_cycles(label, &v.history.items);
        if count > 1 || (count == 1 && cycle_len == 1) {
            return vec![];
        }
        seen.push(v.token.clone());
        self.send_outbound(seg, v)
    }

    fn send_outbound(&mut self, seg: usize, v: Visit<'f>) -> Vec<Visit<'f>> {
        let segment = &self.graph.segments[seg];
        let label = self.ids[&segment.label];
        let mut context = v.context.clone();
        let history = Shared::new(v.history.items.iter().copied().chain([label]).collect());
        let mut out = Vec::new();
        for j in &segment.jumps {
            // The context carries over from one jump to the next, as in
            // Flow Scanner.
            if j.is_loop {
                context.push((j.src, ConnKind::Loop));
            }
            if j.is_fault {
                context.push((j.src, ConnKind::Exception));
            }
            if j.is_no_more_values {
                match right_find(&context, ConnKind::Loop) {
                    Some(z) => context.truncate(z),
                    None => continue,
                }
            }
            let token = if segment.is_multiple_inbound {
                let add = (v.previous, v.current);
                match &v.token {
                    None => Some(Shared::new(Rc::from([add]))),
                    Some(t) if !t.items.contains(&add) => Some(Shared::new(
                        std::iter::once(add)
                            .chain(t.items.iter().copied())
                            .collect(),
                    )),
                    Some(t) => Some(t.clone()),
                }
            } else {
                v.token.clone()
            };
            let current = self.id(j.target);
            out.push(Visit {
                current,
                previous: Some(label),
                context: context.clone(),
                history: history.clone(),
                token,
            });
        }
        out
    }
}

/// The start of the outermost entry, in `context`, of the innermost loop:
/// leaving that loop drops everything from there on.
fn right_find(context: &[(Option<&str>, ConnKind)], kind: ConnKind) -> Option<usize> {
    let mut best = None;
    let mut el = None;
    for (i, x) in context.iter().enumerate().rev() {
        match el {
            None if x.1 == kind => {
                el = Some(x.0);
                best = Some(i);
            }
            Some(e) if *x == (e, kind) => best = Some(i),
            _ => {}
        }
    }
    best
}

/// How many times the path `history` + `target` ends by repeating the cycle
/// that ends at `target`, and that cycle's length (Flow Scanner's
/// `util.find_cycles`, including its Python negative indexing).
fn find_cycles(target: Id, history: &[Id]) -> (usize, usize) {
    let l = history.len() as isize;
    if l == 0 {
        return (0, 0);
    }
    let at = |i: isize| history[if i < 0 { (l + i) as usize } else { i as usize }];
    let (index, cycle): (isize, Vec<Id>) = if at(l - 1) == target {
        (l - 1, vec![target])
    } else {
        let Some(prev) = (1..=l).find(|&i| at(l - i) == target) else {
            return (0, 0);
        };
        let index = l - prev;
        let mut cycle = history[(index + 1) as usize..].to_vec();
        cycle.push(target);
        (index, cycle)
    };
    let cycle_len = cycle.len() as isize;
    let mut counter = 1;
    let mut position = index;
    if cycle_len == 1 {
        while position >= 0 {
            position -= 1;
            if at(position) == target {
                counter += 1;
            } else {
                break;
            }
        }
    } else {
        while position >= cycle_len - 1 {
            let last = position;
            position -= cycle_len;
            if history[(position + 1) as usize..(last + 1) as usize] == cycle[..] {
                counter += 1;
            } else {
                break;
            }
        }
    }
    (counter, cycle.len())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cycles() {
        assert_eq!(find_cycles(1, &[]), (0, 0));
        assert_eq!(find_cycles(9, &[1, 2]), (0, 0));
        // A B X Y Z X Y + Z: the cycle Z X Y repeats once before.
        assert_eq!(find_cycles(5, &[1, 2, 3, 4, 5, 3, 4]), (2, 3));
        assert_eq!(find_cycles(5, &[1, 5, 3]), (1, 2));
        assert_eq!(find_cycles(5, &[1, 5]), (1, 1));
        assert_eq!(find_cycles(5, &[1, 5, 5]), (2, 1));
        // Python's history[-1] wraps around when the whole history matches.
        assert_eq!(find_cycles(5, &[5]), (2, 1));
    }

    #[test]
    fn visits_know_their_parent() {
        let at = |h: &[Id]| Visit {
            current: 0,
            previous: None,
            context: Vec::new(),
            history: Shared::new(h.into()),
            token: None,
        };
        assert!(at(&[]).at_root());
        assert!(at(&[1]).at_root());
        assert!(!at(&[2]).at_root());
        assert!(!at(&[1, 2]).at_root());
        assert!(at(&[1, 2]).extends(&at(&[1])));
        assert!(!at(&[1, 2, 3]).extends(&at(&[1])));
        assert!(!at(&[1, 3]).extends(&at(&[2])));
        assert!(!at(&[1]).extends(&at(&[1])));
    }

    #[test]
    fn right_find_drops_the_whole_loop() {
        let l = ConnKind::Loop;
        let e = ConnKind::Exception;
        assert_eq!(right_find(&[], l), None);
        assert_eq!(right_find(&[(Some("a"), e)], l), None);
        let ctx = [
            (Some("a"), l),
            (Some("b"), l),
            (Some("x"), e),
            (Some("b"), l),
        ];
        assert_eq!(right_find(&ctx, l), Some(1));
    }
}
