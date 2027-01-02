//! The same controls also run through SFGE in scripts/compare_graph.py.
use aplint::{Linter, rules};

#[test]
fn project_calls_report_the_caller_and_terminal_effect() {
    let entry = include_str!("fixtures/graph/Entry.cls");
    let worker = include_str!("fixtures/graph/Worker.cls");
    let unused = include_str!("fixtures/graph/UnusedContract.cls");
    let used = include_str!("fixtures/graph/UsedContract.cls");
    let selected = rules::all()
        .into_iter()
        .filter(|r| r.meta().category == rules::Category::Graph)
        .collect();
    let mut linter = Linter::new(selected);
    assert!(linter.lint("Entry.cls", entry).is_empty());
    linter.set_apex([entry, worker, unused, used]);
    assert!(linter.lint("Worker.cls", worker).is_empty());
    assert!(linter.lint("UsedContract.cls", used).is_empty());
    assert_eq!(linter.lint("UnusedContract.cls", unused)[0].code, "GE001");
    let hits = linter.lint("Entry.cls", entry);
    let mut actual: Vec<_> = hits
        .iter()
        .map(|hit| (hit.line, hit.code.as_ref()))
        .collect();
    actual.sort_unstable();
    assert_eq!(
        actual,
        [(4, "GE002"), (13, "GE003"), (23, "GE002"), (26, "GE002")]
    );
    for (line, trace) in [
        (4, "entry.helper:4 -> worker.save:4 -> DML"),
        (13, "worker.lookup:5 -> Schema"),
        (23, "entry.withworker:23 -> worker.persist:2 -> DML"),
        (26, "entry.direct:26 -> DML"),
    ] {
        assert!(
            hits.iter()
                .any(|hit| hit.line == line && hit.message.ends_with(trace))
        );
    }
}
