//! Navigation is limited to known declaration relationships. ModifierNode
//! exists even on declarations with no explicit modifiers in the Apex source.
use super::{Predicate, Subject};
use crate::rules::helpers;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Scope {
    Call,
    Soql,
    StringLiteral,
    Trigger,
    Return,
    Variables,
    Class,
    EnclosingClass,
    Method,
    Modifiers,
    Annotation,
}

#[derive(Debug, Clone, Copy)]
pub(super) enum Step {
    StringArgument,
    ClassAnnotation,
    DescendantAnnotation,
    Sibling {
        preceding: bool,
        target: Scope,
        nearest: bool,
    },
    AncestorClass,
    NearestClass,
    AncestorMethod,
    Method,
    Modifiers,
    Annotation,
}

#[derive(Debug, Clone, Copy)]
pub(super) enum Flag {
    TriggerMethod,
    RealLoc,
    Nested,
    Constructor,
    StaticInitializer,
    Test,
    TestOrTestSetup,
    Modifier(&'static str),
}

pub(super) const METHODS: &[&str] = &[
    "method_declaration",
    "constructor_declaration",
    "static_initializer",
    "accessor_declaration",
    "trigger_declaration",
];

impl Subject<'_, '_, '_> {
    pub(super) fn exists(&self, step: Step, filters: &[Predicate]) -> bool {
        let accepts = |node| Subject::new(node, self.ctx).accepts(filters);
        match step {
            Step::StringArgument => {
                let Some(args) = self.node.child_by_field_name("arguments") else {
                    return false;
                };
                let mut cursor = args.walk();
                args.named_children(&mut cursor).any(|mut arg| {
                    while arg.kind() == "parenthesized_expression" {
                        let mut cursor = arg.walk();
                        let Some(inner) = arg
                            .named_children(&mut cursor)
                            .find(|n| !helpers::is_comment(*n))
                        else {
                            return false;
                        };
                        arg = inner;
                    }
                    arg.kind() == "string_literal" && accepts(arg)
                })
            }
            Step::ClassAnnotation => helpers::any_descendant(self.node, false, |n| {
                n.kind() == "annotation" && accepts(n)
            }),
            Step::DescendantAnnotation => helpers::any_descendant(self.node, true, |n| {
                n.kind() == "annotation"
                    && helpers::enclosing(n, METHODS) == Some(self.node)
                    && accepts(n)
            }),
            Step::Sibling {
                preceding,
                target,
                nearest,
            } => {
                // PMD places the synthetic invoke method after all local trigger methods.
                if self.node.kind() == "trigger_declaration" {
                    if !preceding {
                        return false;
                    }
                    let Some(block) = self
                        .node
                        .child_by_field_name("body")
                        .and_then(|body| body.named_child(0))
                    else {
                        return false;
                    };
                    let mut cursor = block.walk();
                    let mut methods = block
                        .named_children(&mut cursor)
                        .filter(|n| n.kind() == "method_declaration");
                    return if nearest {
                        methods.last().is_some_and(accepts)
                    } else {
                        methods.any(accepts)
                    };
                }
                let mut current = self.node;
                while let Some(node) = if preceding {
                    current.prev_named_sibling()
                } else {
                    current.next_named_sibling()
                } {
                    current = node;
                    let matches = match target {
                        Scope::Method => METHODS.contains(&node.kind()),
                        Scope::Return => node.kind() == "return_statement",
                        _ => node.kind() == "local_variable_declaration",
                    };
                    if matches {
                        let hit = accepts(node);
                        if nearest || hit {
                            return hit;
                        }
                    }
                }
                !preceding
                    && target == Scope::Method
                    && helpers::enclosing(self.node, &["trigger_declaration"]).is_some_and(accepts)
            }
            Step::AncestorClass => helpers::ancestors(self.node)
                .filter(|n| n.kind() == "class_declaration")
                .any(accepts),
            Step::NearestClass => {
                helpers::enclosing(self.node, &["class_declaration"]).is_some_and(accepts)
            }
            Step::AncestorMethod => helpers::enclosing(self.node, METHODS).is_some_and(accepts),
            Step::Method => {
                let Some(body) = self.node.child_by_field_name("body") else {
                    return false;
                };
                let mut cursor = body.walk();
                body.named_children(&mut cursor)
                    .filter(|n| METHODS.contains(&n.kind()))
                    .any(accepts)
            }
            Step::Modifiers => {
                // PMD inherits the property modifiers only for accessors without their own.
                if self.node.kind() == "accessor_declaration"
                    && helpers::modifiers(self.node).is_none()
                    && let Some(field) = helpers::enclosing(self.node, &["field_declaration"])
                {
                    return accepts(field);
                }
                self.accepts(filters)
            }
            Step::Annotation => {
                let Some(modifiers) = helpers::modifiers(self.node) else {
                    return false;
                };
                let mut cursor = modifiers.walk();
                modifiers
                    .named_children(&mut cursor)
                    .filter(|n| n.kind() == "annotation")
                    .any(accepts)
            }
        }
    }

    pub(super) fn flag(&self, flag: Flag) -> bool {
        match flag {
            Flag::TriggerMethod => {
                self.node.kind() == "trigger_declaration"
                    || helpers::enclosing(self.node, &["trigger_declaration"]).is_some()
            }
            Flag::RealLoc => self.node.kind() != "trigger_declaration",
            Flag::Nested => helpers::enclosing(self.node, &["class_declaration"]).is_some(),
            Flag::Constructor => self.node.kind() == "constructor_declaration",
            Flag::StaticInitializer => self.node.kind() == "static_initializer",
            Flag::Test => helpers::is_test_method(self.node, self.ctx),
            Flag::TestOrTestSetup => {
                helpers::is_test_method(self.node, self.ctx)
                    || helpers::annotation(self.node, "TestSetup", self.ctx).is_some()
            }
            Flag::Modifier("static") if self.node.kind() == "static_initializer" => true,
            Flag::Modifier(keyword) => helpers::has_modifier(self.node, keyword, self.ctx),
        }
    }
}

impl Scope {
    pub(super) fn flag(self, name: &str) -> Option<Flag> {
        use Flag::Modifier;
        Some(match (self, name) {
            (Self::Class | Self::EnclosingClass, "Nested") => Flag::Nested,
            (Self::Method, "RealLoc") => Flag::RealLoc,
            (Self::Method, "Constructor") => Flag::Constructor,
            (Self::Method, "StaticInitializer") => Flag::StaticInitializer,
            (Self::Modifiers, "Test") => Flag::Test,
            (Self::Modifiers, "TestOrTestSetup") => Flag::TestOrTestSetup,
            (Self::Modifiers, "DeprecatedTestMethod") => Modifier("testmethod"),
            (Self::Modifiers, "Static") => Modifier("static"),
            (Self::Modifiers, "Public") => Modifier("public"),
            (Self::Modifiers, "Private") => Modifier("private"),
            (Self::Modifiers, "Protected") => Modifier("protected"),
            (Self::Modifiers, "Global") => Modifier("global"),
            (Self::Modifiers, "Abstract") => Modifier("abstract"),
            (Self::Modifiers, "Virtual") => Modifier("virtual"),
            (Self::Modifiers, "Override") => Modifier("override"),
            (Self::Modifiers, "WithSharing") => Modifier("withsharing"),
            (Self::Modifiers, "WithoutSharing") => Modifier("withoutsharing"),
            (Self::Modifiers, "InheritedSharing") => Modifier("inheritedsharing"),
            _ => return None,
        })
    }
}
