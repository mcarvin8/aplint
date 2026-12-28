//! Navigation is limited to known declaration relationships. ModifierNode
//! exists even on declarations with no explicit modifiers in the Apex source.
use super::{Predicate, Subject};
use crate::rules::helpers;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Scope {
    Call,
    Class,
    EnclosingClass,
    Method,
    Modifiers,
    Annotation,
}

#[derive(Debug, Clone, Copy)]
pub(super) enum Step {
    AncestorClass,
    NearestClass,
    AncestorMethod,
    Method,
    Modifiers,
    Annotation,
}

#[derive(Debug, Clone, Copy)]
pub(super) enum Flag {
    Nested,
    Constructor,
    StaticInitializer,
    Test,
    TestOrTestSetup,
    Modifier(&'static str),
}

const METHODS: &[&str] = &[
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
