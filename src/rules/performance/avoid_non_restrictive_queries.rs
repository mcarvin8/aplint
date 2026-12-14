use crate::rules::prelude::*;

pub struct AvoidNonRestrictiveQueries;

fn is_word(c: char) -> bool {
    c.is_ascii_alphanumeric() || c == '_'
}

/// Replaces `( select ...)` subqueries like PMD's `(?i)\(\s*select\s+[^)]+\)`,
/// so a WHERE or LIMIT inside a subquery doesn't count for the outer query.
fn strip_subqueries(q: &str) -> String {
    let lower = q.to_ascii_lowercase();
    let b = lower.as_bytes();
    let mut out = String::with_capacity(q.len());
    let mut i = 0;
    while i < b.len() {
        if b[i] == b'(' {
            let mut j = i + 1;
            while j < b.len() && b[j].is_ascii_whitespace() {
                j += 1;
            }
            if lower[j..].starts_with("select") {
                // `\s+[^)]+\)`: the text up to the next `)` starts with
                // whitespace and has at least two characters.
                let start = j + 6;
                if let Some(len) = lower[start..].find(')') {
                    if len >= 2 && b[start].is_ascii_whitespace() {
                        out.push_str("(replaced_subquery)");
                        i = start + len + 1;
                        continue;
                    }
                }
            }
        }
        let ch = q[i..].chars().next().unwrap_or(' ');
        out.push(ch);
        i += ch.len_utf8();
    }
    out
}

/// `(select\s+|find\s+)`, case-insensitive, no word boundary (as in PMD).
fn has_select_or_find(q: &str) -> bool {
    let lower = q.to_ascii_lowercase();
    ["select", "find"].iter().any(|kw| {
        lower.match_indices(kw).any(|(i, _)| {
            lower[i + kw.len()..]
                .chars()
                .next()
                .is_some_and(|c| c.is_whitespace())
        })
    })
}

/// `\b(where|limit)\b`, case-insensitive.
fn has_where_or_limit(q: &str) -> bool {
    q.split(|c: char| !is_word(c))
        .any(|w| w.eq_ignore_ascii_case("where") || w.eq_ignore_ascii_case("limit"))
}

/// `SeeAllData=<bool>` on an annotation, if present.
fn see_all_data(ann: Node, ctx: &Ctx) -> Option<bool> {
    let mut found = None;
    any_descendant(ann, false, |kv| {
        if kv.kind() == "annotation_key_value"
            && kv
                .child_by_field_name("key")
                .is_some_and(|k| eq_ci(ctx.text(k), "SeeAllData"))
        {
            found = kv
                .child_by_field_name("value")
                .map(|v| eq_ci(ctx.text(v), "true"));
        }
        found.is_some()
    });
    found
}

/// PMD skips queries in test methods, which only see test data, unless the
/// method (or, failing that, the class's first annotation) sets SeeAllData=true.
fn in_isolated_test(node: Node, ctx: &Ctx) -> bool {
    let Some(method) = enclosing(node, &["method_declaration", "constructor_declaration"]) else {
        return false;
    };
    if !is_test_method(method, ctx) {
        return false;
    }
    if let Some(v) = annotation(method, "isTest", ctx).and_then(|a| see_all_data(a, ctx)) {
        return !v;
    }
    let class_first_annotation = enclosing(method, &["class_declaration"])
        .and_then(modifiers)
        .and_then(|m| {
            let mut c = m.walk();
            m.named_children(&mut c).find(|a| a.kind() == "annotation")
        });
    !class_first_annotation
        .and_then(|a| see_all_data(a, ctx))
        .unwrap_or(false)
}

impl Rule for AvoidNonRestrictiveQueries {
    fn meta(&self) -> &'static Meta {
        &Meta {
            code: "AL504",
            name: "AvoidNonRestrictiveQueries",
            category: Category::Performance,
            severity: Severity::Warning,
            description: "SOQL/SOSL queries without WHERE or LIMIT return every row and can hit governor limits.",
            kinds: &["query_expression"],
        }
    }

    fn check(&self, node: Node, ctx: &mut Ctx) {
        if in_isolated_test(node, ctx) {
            return;
        }
        let text = ctx.text(node);
        let inner = text
            .strip_prefix('[')
            .and_then(|t| t.strip_suffix(']'))
            .unwrap_or(text);
        let q = strip_subqueries(inner);
        if has_select_or_find(&q) && !has_where_or_limit(&q) {
            let kind = if node
                .named_child(0)
                .is_some_and(|c| c.kind() == "sosl_query_body")
            {
                "SOSL"
            } else {
                "SOQL"
            };
            ctx.report(
                node,
                format!("Avoid {kind} queries without a WHERE or LIMIT clause"),
            );
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn subqueries_are_replaced() {
        assert_eq!(
            strip_subqueries("SELECT Id, (SELECT Id FROM Contacts WHERE x = 1) FROM Account"),
            "SELECT Id, (replaced_subquery) FROM Account"
        );
        assert_eq!(
            strip_subqueries("SELECT Id FROM A WHERE Id IN (:ids)"),
            "SELECT Id FROM A WHERE Id IN (:ids)"
        );
        // `\(\s*select`: whitespace after the parenthesis.
        assert_eq!(
            strip_subqueries("a, ( select b from c), d"),
            "a, (replaced_subquery), d"
        );
        assert_eq!(
            strip_subqueries("x(select b from c)"),
            "x(replaced_subquery)"
        );
        // `select\s+[^)]+`: whitespace after the keyword, then more text.
        assert_eq!(strip_subqueries("(selectab)"), "(selectab)");
        assert_eq!(strip_subqueries("(select )"), "(select )");
        assert_eq!(strip_subqueries("x (  "), "x (  ");
    }

    #[test]
    fn keywords() {
        assert!(has_select_or_find("select\nId from A"));
        assert!(!has_select_or_find("selected"));
        assert!(has_where_or_limit("SELECT Id FROM A LIMIT 1"));
        assert!(!has_where_or_limit("SELECT Id FROM A_where_x"));
    }
}
