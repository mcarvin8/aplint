//! A port of PMD's `StdCyclomaticComplexityRule`. A method scores 1, plus 1
//! for each `if` (and `else if`), loop, ternary and `try` statement; `&&`,
//! `||`, `switch` and `catch` clauses add nothing. Every method counts toward
//! its class, including abstract methods, each static block (`<clinit>`) and
//! each property accessor (`__sfdc_<name>`, even `get;`). A class scores the
//! rounded average of 1 plus its methods' scores plus decision points in its
//! field and instance initializers, over its method count (1 with no
//! methods), and is reported when that average or its highest method reaches
//! the level. Interfaces and enums aren't scored.

use crate::rules::prelude::*;

pub struct StdCyclomaticComplexity;

/// Decision points below `root`. Like PMD, nothing below a comparison or
/// `&&` / `||` counts (its `BooleanExpression` visitor stops there).
fn decisions(root: Node, ctx: &Ctx) -> usize {
    let mut n = 0;
    let mut c = root.walk();
    if !c.goto_first_child() {
        return 0;
    }
    loop {
        let node = c.node();
        let kind = node.k();
        if matches!(
            kind,
            "if_statement"
                | "for_statement"
                | "enhanced_for_statement"
                | "while_statement"
                | "do_statement"
                | "ternary_expression"
                | "try_statement"
        ) {
            n += 1;
        }
        let boolean = kind == "binary_expression"
            && matches!(
                binary_op(node, ctx),
                Some("==" | "!=" | "===" | "!==" | "<" | ">" | "<=" | ">=" | "&&" | "||")
            );
        if !boolean && c.goto_first_child() {
            continue;
        }
        while !c.goto_next_sibling() {
            if !c.goto_parent() {
                return n;
            }
        }
    }
}

/// `Math.rint`: to the nearest integer, ties to even.
fn rint(x: f64) -> usize {
    x.round_ties_even() as usize
}

struct Scored<'t> {
    anchor: Node<'t>,
    what: &'static str,
    name: &'t str,
    score: usize,
}

impl Rule for StdCyclomaticComplexity {
    fn meta(&self) -> &'static Meta {
        &Meta {
            code: "AL305",
            name: "StdCyclomaticComplexity",
            category: Category::Design,
            severity: Severity::Warning,
            description: "Methods and classes (on average) with 10+ if statements, loops, ternaries and try statements are hard to test and maintain.",
            kinds: &["class_declaration", "trigger_declaration"],
        }
    }

    fn check(&self, node: Node, ctx: &mut Ctx) {
        let opts = &ctx.options.std_cyclomatic_complexity;
        let (level, classes, methods) = (
            opts.report_level,
            opts.show_classes_complexity,
            opts.show_methods_complexity,
        );
        let name = name_of(node, ctx).unwrap_or("?");
        let anchor = node.child_by_field_name("name").unwrap_or(node);
        let body = node.child_by_field_name("body");
        let mut scored = vec![];
        // Decision points outside methods (field and instance initializers).
        let mut extra = 0;
        if node.kind() == "trigger_declaration" {
            // PMD scores the trigger body as a method named `invoke`.
            scored.push(Scored {
                anchor,
                what: "method",
                name: "invoke",
                score: 1 + body.map_or(0, |b| decisions(b, ctx)),
            });
        } else if let Some(body) = body {
            let mut c = body.walk();
            for m in body.named_children(&mut c) {
                match m.kind() {
                    "method_declaration" | "constructor_declaration" => {
                        let ctor = m.kind() == "constructor_declaration";
                        scored.push(Scored {
                            anchor: m.child_by_field_name("name").unwrap_or(m),
                            what: if ctor { "constructor" } else { "method" },
                            // A constructor is named like the class, as PMD spells it.
                            name: if ctor {
                                name
                            } else {
                                name_of(m, ctx).unwrap_or("?")
                            },
                            score: 1 + m
                                .child_by_field_name("body")
                                .map_or(0, |b| decisions(b, ctx)),
                        });
                    }
                    "static_initializer" => scored.push(Scored {
                        anchor: m,
                        what: "method",
                        name: "<clinit>",
                        score: 1 + decisions(m, ctx),
                    }),
                    "field_declaration" => {
                        let mut c = m.walk();
                        let list = m
                            .named_children(&mut c)
                            .find(|x| x.kind() == "accessor_list");
                        let Some(list) = list else {
                            extra += decisions(m, ctx);
                            continue;
                        };
                        let pname = m
                            .child_by_field_name("declarator")
                            .and_then(|d| d.child_by_field_name("name"))
                            .map_or("", |p| ctx.text(p));
                        let mut c = list.walk();
                        let accessors = list
                            .named_children(&mut c)
                            .filter(|a| a.kind() == "accessor_declaration");
                        for acc in accessors {
                            scored.push(Scored {
                                anchor: acc,
                                what: "method",
                                name: pname,
                                score: 1 + decisions(acc, ctx),
                            });
                        }
                    }
                    "block" => extra += decisions(m, ctx),
                    _ => {}
                }
            }
        }
        let highest = scored.iter().map(|s| s.score).max().unwrap_or(0);
        if methods {
            for s in &scored {
                if s.score >= level {
                    let name = if s.anchor.kind() == "accessor_declaration" {
                        format!("__sfdc_{}", s.name)
                    } else {
                        s.name.to_string()
                    };
                    ctx.report(
                        s.anchor,
                        format!(
                            "The {} '{name}' has a Standard Cyclomatic Complexity of {}.",
                            s.what, s.score
                        ),
                    );
                }
            }
        }
        if !classes {
            return;
        }
        let average = if scored.is_empty() {
            1
        } else {
            let total = 1 + extra + scored.iter().map(|s| s.score).sum::<usize>();
            rint(total as f64 / scored.len() as f64)
        };
        if average >= level || highest >= level {
            let what = if node.kind() == "trigger_declaration" {
                "trigger"
            } else {
                "class"
            };
            ctx.report(
                anchor,
                format!(
                    "The {what} '{name}' has a Standard Cyclomatic Complexity of {average} (Highest = {highest})."
                ),
            );
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rint_ties_to_even() {
        assert_eq!(rint(2.5), 2);
        assert_eq!(rint(3.5), 4);
        assert_eq!(rint(1.75), 2);
        assert_eq!(rint(1.25), 1);
    }
}
