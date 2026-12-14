use crate::flow::crawl::ConnKind;
use crate::flow::{FlowCtx, tag};
use crate::rules::prelude::*;
use std::collections::BTreeSet;

pub struct DbInLoop;

const DB_TAGS: &[&str] = &[
    "recordLookups",
    "recordCreates",
    "recordUpdates",
    "recordDeletes",
];

impl Rule for DbInLoop {
    fn meta(&self) -> &'static Meta {
        &Meta {
            code: "AL702",
            name: "DbInLoop",
            category: Category::Flow,
            severity: Severity::Error,
            description: "Database operations inside a loop should be bulkified with collection variables.",
            kinds: &[],
        }
    }

    fn check_flow(&self, ctx: &mut FlowCtx) {
        // Only a loop puts the crawl inside a loop body, so without a loop
        // and a database element there is nothing to find (and no need for
        // the crawl, which is the costly part).
        let els = || ctx.flow.root().descendants().map(tag);
        if !els().any(|t| t.ends_with("loops")) || !els().any(|t| DB_TAGS.contains(&t)) {
            return;
        }
        let Some(graph) = ctx.graph() else { return };
        // Element name -> innermost loop, for each database element the
        // crawl reaches directly inside a loop body (not on a fault path).
        let mut hits = BTreeSet::new();
        graph.crawl(|seg, context| {
            let Some(&(Some(lp), ConnKind::Loop)) = context.last() else {
                return;
            };
            for &(el, t) in &seg.traversed {
                if let Some(el) = el
                    && DB_TAGS.contains(&t)
                {
                    hits.insert((el, lp));
                }
            }
        });
        let mut reported = BTreeSet::new();
        let found: Vec<_> = hits
            .into_iter()
            .filter(|(el, _)| reported.insert(*el))
            .filter_map(|(el, lp)| graph.get(Some(el)).map(|n| (n, el, lp)))
            .collect();
        for (n, el, lp) in found {
            ctx.report(
                n,
                format!("'{el}' accesses the database inside the loop '{lp}'"),
            );
        }
    }
}
