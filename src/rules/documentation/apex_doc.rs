//! A port of PMD's `ApexDocRule`, including how PMD attaches `/** */`
//! comments: each one belongs to the first class, interface, property, field
//! or method that starts after it (wherever that is), where a class starts at
//! its `class` keyword, a property at its type, a field at its name, a method
//! at its name and an accessor at `get` / `set`. A comment before a field is
//! therefore used up by the field.

use crate::rules::prelude::*;

pub struct ApexDoc;

const MISSING_COMMENT: &str = "Missing ApexDoc comment";
const MISSING_DESCRIPTION: &str = "Missing ApexDoc main description";
const MISSING_RETURN: &str = "Missing ApexDoc @return";
const UNEXPECTED_RETURN: &str = "Unexpected ApexDoc @return";
const MISMATCHED_PARAM: &str = "Missing or mismatched ApexDoc @param";

/// A node a doc comment can attach to, and whether the rule checks it.
struct Candidate<'t> {
    start: usize,
    node: Node<'t>,
    checked: bool,
}

fn token<'t>(n: Node<'t>, kind: &str) -> Option<Node<'t>> {
    let mut c = n.walk();
    n.children(&mut c).find(|t| t.kind() == kind)
}

fn accessor_list(decl: Node) -> Option<Node> {
    let mut c = decl.walk();
    decl.named_children(&mut c)
        .find(|n| n.kind() == "accessor_list")
}

/// Collect candidates in the declarations under `n` (a type body or the file).
fn collect<'t>(n: Node<'t>, out: &mut Vec<Candidate<'t>>) {
    let mut c = n.walk();
    for m in n.named_children(&mut c) {
        match m.kind() {
            "class_declaration" | "interface_declaration" => {
                let kw = if m.kind() == "class_declaration" {
                    "class"
                } else {
                    "interface"
                };
                let start = token(m, kw).map_or(m.start_byte(), |t| t.start_byte());
                out.push(Candidate {
                    start,
                    node: m,
                    checked: true,
                });
                if let Some(body) = m.child_by_field_name("body") {
                    collect(body, out);
                }
            }
            "trigger_declaration" => {
                if let Some(body) = m.child_by_field_name("body") {
                    collect(body, out);
                }
            }
            // A trigger's body block holds its methods.
            "trigger_body" | "block" => collect(m, out),
            "method_declaration" | "constructor_declaration" => out.push(Candidate {
                start: m
                    .child_by_field_name("name")
                    .map_or(m.start_byte(), |t| t.start_byte()),
                node: m,
                checked: true,
            }),
            "static_initializer" => out.push(Candidate {
                start: m.start_byte(),
                node: m,
                checked: true,
            }),
            // An anonymous script's top-level variables are fields to PMD.
            "local_variable_declaration" if n.kind() == "parser_output" => {
                let mut dc = m.walk();
                for d in m.children_by_field_name("declarator", &mut dc) {
                    out.push(Candidate {
                        start: d
                            .child_by_field_name("name")
                            .map_or(d.start_byte(), |t| t.start_byte()),
                        node: d,
                        checked: false,
                    });
                }
            }
            "field_declaration" => {
                if let Some(list) = accessor_list(m) {
                    out.push(Candidate {
                        start: m
                            .child_by_field_name("type")
                            .map_or(m.start_byte(), |t| t.start_byte()),
                        node: m,
                        checked: true,
                    });
                    let mut lc = list.walk();
                    for acc in list.named_children(&mut lc) {
                        let at = token(acc, "get").or_else(|| token(acc, "set"));
                        out.push(Candidate {
                            start: at.map_or(acc.start_byte(), |t| t.start_byte()),
                            node: acc,
                            checked: false,
                        });
                    }
                } else {
                    let mut dc = m.walk();
                    for d in m.children_by_field_name("declarator", &mut dc) {
                        out.push(Candidate {
                            start: d
                                .child_by_field_name("name")
                                .map_or(d.start_byte(), |t| t.start_byte()),
                            node: d,
                            checked: false,
                        });
                    }
                }
            }
            _ => {}
        }
    }
}

/// What a doc comment says, as PMD reads it.
struct Doc {
    has_description: bool,
    has_return: bool,
    params: Vec<String>,
}

const FIRST_TAGS: &[&str] = &[
    "param",
    "return",
    "throws",
    "exception",
    "deprecated",
    "since",
    "see",
    "author",
    "version",
];

/// Byte offset of the first `@<tag>` followed by whitespace (case-insensitive).
fn first_tag(text: &str) -> usize {
    let b = text.as_bytes();
    for (i, _) in text.match_indices('@') {
        for tag in FIRST_TAGS {
            let end = i + 1 + tag.len();
            if end < b.len()
                && b[i + 1..end].eq_ignore_ascii_case(tag.as_bytes())
                && b[end].is_ascii_whitespace()
            {
                return i;
            }
        }
    }
    text.len()
}

/// PMD's `hasMainDescription`: text before the first tag, without the
/// comment markers and the leading `*` of each line, isn't blank.
fn has_description(text: &str) -> bool {
    let mut before = &text[..first_tag(text)];
    before = before.strip_prefix("/**").unwrap_or(before);
    let before = before.strip_suffix("*/").unwrap_or(before);
    before.lines().any(|line| {
        let line = line.trim_start();
        let stars = line.bytes().take_while(|&c| c == b'*').count();
        // `\*+(?!/)`: the stars before a `/` can't all go.
        let strip = if line[stars..].starts_with('/') {
            stars.saturating_sub(1)
        } else {
            stars
        };
        !line[strip..].trim().is_empty()
    })
}

fn is_word(c: u8) -> bool {
    c.is_ascii_alphanumeric() || c == b'_'
}

fn parse_doc(text: &str) -> Doc {
    let b = text.as_bytes();
    // `@return\s` (case-sensitive).
    let has_return = text
        .match_indices("@return")
        .any(|(i, s)| b.get(i + s.len()).is_some_and(u8::is_ascii_whitespace));
    // `@param\s+(\w+)\s`.
    let mut params = Vec::new();
    for (i, s) in text.match_indices("@param") {
        let mut j = i + s.len();
        let ws = j;
        while j < b.len() && b[j].is_ascii_whitespace() {
            j += 1;
        }
        if j == ws {
            continue;
        }
        let name = j;
        while j < b.len() && is_word(b[j]) {
            j += 1;
        }
        if j > name && b.get(j).is_some_and(u8::is_ascii_whitespace) {
            params.push(text[name..j].to_string());
        }
    }
    Doc {
        has_description: has_description(text),
        has_return,
        params,
    }
}

impl Rule for ApexDoc {
    fn meta(&self) -> &'static Meta {
        &Meta {
            code: "AL801",
            name: "ApexDoc",
            category: Category::Documentation,
            severity: Severity::Info,
            description: "Public and global classes, interfaces, methods and properties should \
                          have an ApexDoc comment with a description, `@param` for each \
                          parameter and `@return` for a non-void method.",
            kinds: &["parser_output"],
        }
    }

    fn check(&self, root: Node, ctx: &mut Ctx) {
        let mut cands = Vec::new();
        collect(root, &mut cands);
        if cands.is_empty() {
            return;
        }
        cands.sort_by_key(|c| c.start);
        // Attach each doc comment to the first candidate starting after it;
        // the last comment wins.
        let mut docs: Vec<Option<Node>> = vec![None; cands.len()];
        for (i, _) in ctx.src.match_indices("/**") {
            let Some(comment) = root
                .descendant_for_byte_range(i, i + 3)
                .filter(|n| n.kind() == "block_comment" && n.start_byte() == i)
            else {
                continue;
            };
            let k = cands.partition_point(|c| c.start < i);
            if k < cands.len() {
                docs[k] = Some(comment);
            }
        }
        let opts = &ctx.options.apex_doc;
        let (private, protected, description, property) = (
            opts.report_private,
            opts.report_protected,
            opts.report_missing_description,
            opts.report_property,
        );
        for (cand, doc) in cands.iter().zip(docs) {
            if !cand.checked {
                continue;
            }
            let n = cand.node;
            let anchor = match n.kind() {
                "class_declaration" => token(n, "class").unwrap_or(n),
                "interface_declaration" => token(n, "interface").unwrap_or(n),
                "field_declaration" => n.child_by_field_name("type").unwrap_or(n),
                "static_initializer" => n,
                _ => n.child_by_field_name("name").unwrap_or(n),
            };
            let Some(doc) = doc else {
                if should_have_docs(n, private, protected, property, ctx) {
                    ctx.report(anchor, MISSING_COMMENT);
                }
                continue;
            };
            let doc = parse_doc(ctx.text(doc));
            if description && !doc.has_description {
                ctx.report(anchor, MISSING_DESCRIPTION);
            }
            if !matches!(
                n.kind(),
                "method_declaration" | "constructor_declaration" | "static_initializer"
            ) {
                continue;
            }
            let returns = n.kind() == "method_declaration"
                && n.child_by_field_name("type")
                    .is_some_and(|t| t.kind() != "void_type");
            if doc.has_return != returns {
                ctx.report(
                    anchor,
                    if returns {
                        MISSING_RETURN
                    } else {
                        UNEXPECTED_RETURN
                    },
                );
            }
            let mut params = Vec::new();
            if let Some(ps) = n.child_by_field_name("parameters") {
                let mut c = ps.walk();
                for p in ps.named_children(&mut c) {
                    if let Some(name) = p.child_by_field_name("name") {
                        params.push(ctx.text(name));
                    }
                }
            }
            if doc.params != params {
                ctx.report(anchor, MISMATCHED_PARAM);
            }
        }
    }
}

/// PMD's `shouldHaveApexDocs`.
fn should_have_docs(n: Node, private: bool, protected: bool, property: bool, ctx: &Ctx) -> bool {
    if n.kind() == "static_initializer" {
        return false;
    }
    // An `@IsTest` anywhere in it (a class's methods too) exempts it.
    let is_test = |a: Node| {
        a.kind() == "annotation"
            && a.child_by_field_name("name")
                .is_some_and(|x| eq_ci(ctx.text(x), "IsTest"))
    };
    let own_test = modifiers(n).is_some_and(|m| {
        let mut c = m.walk();
        m.named_children(&mut c).any(is_test)
    });
    if own_test
        || (n.kind() == "class_declaration"
            && crate::rules::contains_ci(ctx.src, "istest")
            && any_descendant(n, false, is_test))
    {
        return false;
    }
    if n.kind() == "field_declaration" && !property {
        return false;
    }
    // Interface methods are implicitly public.
    if n.kind() == "method_declaration" && modifiers(n).is_none() {
        return n.parent().is_some_and(|p| p.kind() == "interface_body");
    }
    let has = |kw| has_modifier(n, kw, ctx);
    (has("public")
        || has("global")
        || (private && has("private"))
        || (protected && has("protected")))
        && !has("override")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_doc_comments_like_pmd() {
        let d = parse_doc("/**\n * Does it.\n * @param a the a\n * @return it\n */");
        assert!(d.has_description && d.has_return);
        assert_eq!(d.params, ["a"]);
        assert!(!has_description("/**\n * @param a x\n */"));
        assert!(!has_description("/** */"));
        assert!(!has_description("/**\n *\n */"));
        assert!(has_description("/** Foo */"));
        assert!(!parse_doc("/** @Return x */").has_return);
        assert!(parse_doc("/** @param a\n */").params == ["a"]);
    }
}
