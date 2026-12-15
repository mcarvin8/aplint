//! Flow metadata (`.flow-meta.xml`, or `.flow` in the Metadata API format),
//! parsed for the `flow` rules.
//!
//! Elements are matched by local name, ignoring the metadata namespace, and
//! located at their start tag, like Code Analyzer's Flow Scanner.

use crate::rules::{Meta, options::Options};

pub mod crawl;
pub mod subflows;
pub mod taint;

pub use roxmltree::Node;

/// True if `path` names a flow file.
pub fn is_flow_path(path: &str) -> bool {
    let lower = path.to_ascii_lowercase();
    lower.ends_with(".flow-meta.xml") || lower.ends_with(".flow")
}

/// The flow's API name: its file name without `.flow-meta.xml` or `.flow`.
pub fn flow_name(file_name: &str) -> Option<&str> {
    let lower = file_name.to_ascii_lowercase();
    [".flow-meta.xml", ".flow"]
        .iter()
        .find(|ext| lower.ends_with(*ext))
        .map(|ext| &file_name[..file_name.len() - ext.len()])
}

/// A parsed flow.
pub struct Flow<'a> {
    pub doc: roxmltree::Document<'a>,
    /// Byte offset of each line start, built on the first `position` call.
    line_starts: std::sync::OnceLock<Vec<usize>>,
}

impl<'a> Flow<'a> {
    pub fn parse(src: &'a str) -> Option<Self> {
        roxmltree::Document::parse(src).ok().map(|doc| Flow {
            doc,
            line_starts: std::sync::OnceLock::new(),
        })
    }

    /// True if Flow Scanner would scan the flow: it has a `<label>` and one
    /// `<start>` or one `<startElementReference>`. Flow Scanner reports
    /// nothing for other flows (unfinished drafts), so aplint skips them too.
    pub fn is_scannable(&self) -> bool {
        child(self.root(), "label").is_some()
            && ["start", "startElementReference"]
                .iter()
                .any(|&s| children(self.root(), s).count() == 1)
    }

    /// The `<Flow>` element.
    pub fn root(&self) -> Node<'_, 'a> {
        self.doc.root_element()
    }

    /// 1-based line and column (in characters) of `n`'s start tag.
    pub fn position(&self, n: Node) -> (usize, usize) {
        // Not `Document::text_pos_at`, which scans from the start of the
        // file on every call.
        let src = self.doc.input_text();
        let starts = self.line_starts.get_or_init(|| {
            std::iter::once(0)
                .chain(src.match_indices('\n').map(|(i, _)| i + 1))
                .collect()
        });
        let pos = n.range().start;
        let line = starts.partition_point(|&s| s <= pos);
        let col = src[starts[line - 1]..pos].chars().count() + 1;
        (line, col)
    }
}

/// Local (namespace-free) name of an element; empty for other nodes.
pub fn tag<'a>(n: Node<'a, '_>) -> &'a str {
    if n.is_element() {
        n.tag_name().name()
    } else {
        ""
    }
}

/// Child elements of `n` named `name` (not recursive).
pub fn children<'a, 'i>(n: Node<'a, 'i>, name: &'static str) -> impl Iterator<Item = Node<'a, 'i>> {
    n.children().filter(move |c| tag(*c) == name)
}

/// The first child element of `n` named `name`.
pub fn child<'a, 'i>(n: Node<'a, 'i>, name: &'static str) -> Option<Node<'a, 'i>> {
    children(n, name).next()
}

/// Text of the first child element named `name`.
pub fn child_text<'a>(n: Node<'a, '_>, name: &'static str) -> Option<&'a str> {
    child(n, name).and_then(|c| c.text())
}

/// Descendant elements of `n` named `name`, in document order.
pub fn descendants<'a, 'i>(
    n: Node<'a, 'i>,
    name: &'static str,
) -> impl Iterator<Item = Node<'a, 'i>> {
    n.descendants().skip(1).filter(move |c| tag(*c) == name)
}

/// The element's `<name>`, if it has one.
pub fn name<'a>(n: Node<'a, '_>) -> Option<&'a str> {
    child_text(n, "name")
}

/// Every element with a `<name>` child (any depth), except
/// `processMetadataValues`: Flow Scanner's "named elements".
pub fn named_elements<'i, 'a>(flow: &'i Flow<'a>) -> impl Iterator<Item = Node<'i, 'a>> {
    flow.root().descendants().skip(1).filter(|n| {
        n.is_element() && tag(*n) != "processMetadataValues" && child(*n, "name").is_some()
    })
}

/// A finding in a flow, before it is tied to a file path.
pub struct FlowFinding {
    pub line: usize,
    pub column: usize,
    pub meta: &'static Meta,
    pub message: String,
}

/// Per-file state handed to flow rules.
pub struct FlowCtx<'f, 'a> {
    pub flow: &'f Flow<'a>,
    pub options: &'f Options,
    pub(crate) rule: &'static Meta,
    pub(crate) findings: Vec<FlowFinding>,
    /// Subflow elements of this flow that close a cycle of subflow calls,
    /// when the linter was given the workspace's flows.
    pub cycles: &'f [subflows::Cycle],
    graph: std::cell::OnceCell<Option<crawl::Graph<'f, 'a>>>,
    taint: std::cell::OnceCell<taint::Taint>,
    /// Dataflow findings across the workspace, when the linter was given
    /// its flows, and this flow's path in it.
    pub(crate) dataflow: Option<(&'f taint::Dataflow, &'f str)>,
}

impl<'f, 'a> FlowCtx<'f, 'a> {
    pub(crate) fn new(flow: &'f Flow<'a>, options: &'f Options, rule: &'static Meta) -> Self {
        FlowCtx {
            flow,
            options,
            rule,
            findings: Vec::new(),
            cycles: &[],
            graph: std::cell::OnceCell::new(),
            taint: std::cell::OnceCell::new(),
            dataflow: None,
        }
    }

    /// The flow's control-flow graph, built on first use; `None` if Flow
    /// Scanner could not build it either.
    pub fn graph(&self) -> Option<&crawl::Graph<'f, 'a>> {
        self.graph
            .get_or_init(|| crawl::Graph::build(self.flow))
            .as_ref()
    }

    /// The dataflow findings shared by the rules built on them, computed on
    /// first use. With the workspace's flows, a flow that calls subflows has
    /// the findings of its scan as the root (following them), and every flow
    /// gets those found in it by the scans of the flows that call it.
    pub fn taint(&self) -> &taint::Taint {
        self.taint.get_or_init(|| {
            let (rooted, found) = match self.dataflow {
                Some((d, path)) => (d.rooted(path), d.findings(path)),
                None => (false, None),
            };
            let mut t = match self.graph() {
                Some(g) if !rooted => taint::analyze(self.flow, g),
                _ => taint::Taint::default(),
            };
            if let Some(f) = found {
                t.merge(f);
            }
            t
        })
    }

    /// Report a finding for the current rule at a line and column.
    pub fn report_at(&mut self, line: usize, column: usize, message: impl Into<String>) {
        self.findings.push(FlowFinding {
            line,
            column,
            meta: self.rule,
            message: message.into(),
        });
    }

    /// Report a finding for the current rule at element `n`.
    pub fn report(&mut self, n: Node, message: impl Into<String>) {
        let (line, column) = self.flow.position(n);
        self.findings.push(FlowFinding {
            line,
            column,
            meta: self.rule,
            message: message.into(),
        });
    }

    /// Report a finding at a given line (column 1).
    pub fn report_at_line(&mut self, line: usize, message: impl Into<String>) {
        self.findings.push(FlowFinding {
            line,
            column: 1,
            meta: self.rule,
            message: message.into(),
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn paths_and_names() {
        assert!(is_flow_path("force-app/flows/A.flow-meta.xml"));
        assert!(is_flow_path("flows/A.FLOW"));
        assert!(!is_flow_path("A.flowx"));
        assert!(!is_flow_path("A.cls"));
        assert_eq!(flow_name("My_Flow.flow-meta.xml"), Some("My_Flow"));
        assert_eq!(flow_name("My_Flow.flow"), Some("My_Flow"));
        assert_eq!(flow_name("My_Flow.cls"), None);
    }

    #[test]
    fn positions_and_helpers() {
        let src = "<?xml version=\"1.0\"?>\n<Flow xmlns=\"http://soap.sforce.com/2006/04/metadata\">\n  <loops>\n    <name>L</name>\n  </loops>\n  <processMetadataValues><name>x</name></processMetadataValues>\n</Flow>\n";
        let flow = Flow::parse(src).unwrap();
        let loops = child(flow.root(), "loops").unwrap();
        assert_eq!(flow.position(loops), (3, 3));
        assert_eq!(flow.position(flow.root()), (2, 1));
        let wide = Flow::parse("<Flow>\n\u{e9}\u{e9}<a/></Flow>").unwrap();
        assert_eq!(wide.position(child(wide.root(), "a").unwrap()), (2, 3));
        assert_eq!(name(loops), Some("L"));
        let named: Vec<_> = named_elements(&flow).map(|n| tag(n)).collect();
        assert_eq!(named, vec!["loops"]);
        assert_eq!(descendants(flow.root(), "name").count(), 2);
        assert!(Flow::parse("<Flow>").is_none());
    }
}
