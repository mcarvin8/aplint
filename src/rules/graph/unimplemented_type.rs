use super::*;

pub(super) struct UnimplementedType;

impl Rule for UnimplementedType {
    fn meta(&self) -> &'static Meta {
        &Meta {
            code: "GE001",
            name: "UnimplementedType",
            category: Category::Graph,
            severity: Severity::Info,
            description: "A non-global Apex interface or abstract class has no known subtype in this project.",
            kinds: &["interface_declaration", "class_declaration"],
        }
    }

    fn check(&self, node: Node, ctx: &mut Ctx) {
        let Some(graph) = ctx.project.and_then(|p| p.graph.as_deref()) else {
            return;
        };
        if node.has_error()
            || ancestors(node).any(|p| TYPE_DECLS.contains(&p.kind()))
            || has_modifier(node, "global", ctx)
            || is_test_class(node, ctx)
            || (node.kind() == "class_declaration" && !has_modifier(node, "abstract", ctx))
        {
            return;
        }
        let Some(id) = node.child_by_field_name("name") else {
            return;
        };
        let name = ctx.text(id);
        let key = name.to_ascii_lowercase();
        if graph.declarations.get(&key) == Some(&true) && !graph.extended.contains(&key) {
            ctx.report(id,format!("No implementation or extension of '{name}' was found in the indexed Apex sources."));
        }
    }
}
