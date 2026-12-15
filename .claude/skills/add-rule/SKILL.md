---
name: add-rule
description: Add or change an aplint lint rule. Use when porting a PMD Apex rule, adding a new rule, or fixing a rule's false positives or negatives.
metadata:
  internal: true
---

# Adding a rule

1. Find the PMD rule: name, category (`bestpractices`, `codestyle`, `design`,
   `errorprone`, `performance`, `security`, `documentation`) and default
   properties. Use the exact PMD name: `compare.yml` matches findings by it, and
   `aplint rules --format pmd-ruleset` builds `category/apex/<cat>.xml/<Name>`
   from it.
2. Pick the next free code in the category's range (`AL1xx` ... `AL6xx`,
   `AL8xx` documentation).
   Codes are never reused or renumbered once released.
3. Create `src/rules/<category>/<snake_name>.rs`:

   ```rust
   use crate::rules::prelude::*;

   pub struct MyRule;

   impl Rule for MyRule {
       fn meta(&self) -> &'static Meta {
           &Meta {
               code: "AL4xx",
               name: "MyRule",
               category: Category::ErrorProne,
               severity: Severity::Warning,
               description: "One sentence on why this matters.",
               kinds: &["method_invocation"],
           }
       }

       fn check(&self, node: Node, ctx: &mut Ctx) {
           // ctx.report(node, "message");
       }
   }
   ```

   `kinds` are the tree-sitter node kinds `check` is called for. Find them with
   `cargo run --example dump_ast -- Sample.cls`. Prefer helpers in
   `src/rules/helpers.rs` (`call`, `is_call`, `args`, `annotation`,
   `has_modifier`, `find_var`, `any_descendant`, ...). Apex is
   case-insensitive: compare names with `eq_ci` / `eq_ci_ws`.
4. Register it in `src/rules/<category>/mod.rs`.
5. Add `tests/fixtures/rules/AL4xx.cls` (more variants as `AL4xx_<what>.cls`)
   with positive cases marked `// expect: AL4xx` and negative cases unmarked.
   Mirror PMD's own test cases where possible.
6. Add the rule to the table in `README.md`.
7. Run the `verify` skill, then check for false positives on real code (see
   `verify`, "Real code and PMD").
8. If the rule deliberately differs from PMD, say so in `description`.
9. If PMD's rule has properties (thresholds, `strictMode`, ...), add an options
   struct to `src/rules/options.rs` with the PMD property names and defaults,
   match the rule name in `Options::set`, and read it from `ctx.options`. Test
   it in `tests/config.rs` and list it in the README's Configuration example.
10. Keep it fast (CodSpeed fails a PR on a regression of about 10%; see
    CONTRIBUTING.md, "Performance"):

    - `Node::parent()` searches down from the root, so it is slow under wide
      class bodies; pass the context down or use `child_with_descendant`.
    - `Node::kind()` measures and checks the name string on every call; in a
      walk over every node, use `FastKind::k()` (in `helpers.rs`).
    - `Node::walk()` allocates a cursor; a recursive walk can reuse a pool of
      cursors with `TreeCursor::reset`.
    - A cheap text check on the source (for `[`, a method name or
      `SuppressWarnings`) can skip a file before any tree walk.

## Flow rules (`AL7xx`)

Flow rules mirror Code Analyzer's Flow Scanner rules (Python, in
`@salesforce/code-analyzer-flow-engine`, `FlowScanner/queries/`) by name and
severity (Critical/High error, Moderate warning, Low info). Their code and
Lightning Flow Scanner aliases are in `ALIASES` in `src/rules/flow/mod.rs`.
They use `category: Category::Flow` and `kinds: &[]`, implement
`check_flow(&self, ctx: &mut FlowCtx)` instead of `check`, and use the helpers
in `src/flow.rs` (`children`, `child`, `descendants`, `named_elements`, ...),
which mirror Flow Scanner's `parse_utils` (direct children vs. descendants
matters). Rules that follow connectors use `ctx.graph()` (`src/flow/crawl.rs`,
a port of Flow Scanner's control-flow graph and crawl). Check parity by
running Flow Scanner's Python on sample flows and comparing findings as sets
(it reports some twice and skips flows it fails on). Fixtures are `tests/fixtures/rules/AL7xx.flow-meta.xml` with
`<!-- expect: AL7xx -->` on the reported element's start-tag line, and the
README's flow rules table lists them.
