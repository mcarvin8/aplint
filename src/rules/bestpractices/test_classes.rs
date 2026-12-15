//! Walking test classes the way PMD's `AbstractApexUnitTestRule` does.

use crate::rules::prelude::*;

/// Call `f` for every `@IsTest` class in the file whose enclosing classes are
/// all `@IsTest` too (PMD stops at the first class that isn't a test class).
pub(super) fn for_each_test_class<'t>(
    root: Node<'t>,
    ctx: &mut Ctx,
    f: &mut impl FnMut(Node<'t>, &mut Ctx),
) {
    let mut c = root.walk();
    let children: Vec<Node> = root.named_children(&mut c).collect();
    for class in children {
        if class.kind() != "class_declaration" || !is_test_class(class, ctx) {
            continue;
        }
        f(class, ctx);
        if let Some(body) = class.child_by_field_name("body") {
            for_each_test_class(body, ctx, f);
        }
    }
}
