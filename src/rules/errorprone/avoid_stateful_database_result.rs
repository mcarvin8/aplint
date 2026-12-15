use crate::rules::prelude::*;

pub struct AvoidStatefulDatabaseResult;

const RESULT_TYPES: &[&str] = &[
    "database.leadconvertresult",
    "database.deleteresult",
    "database.emptyrecyclebinresult",
    "database.mergeresult",
    "database.saveresult",
    "database.undeleteresult",
    "database.upsertresult",
];

impl Rule for AvoidStatefulDatabaseResult {
    fn meta(&self) -> &'static Meta {
        &Meta {
            code: "AL412",
            name: "AvoidStatefulDatabaseResult",
            category: Category::ErrorProne,
            severity: Severity::Error,
            description: "`Database.*Result` instance fields of a `Database.Stateful` class can \
                          fail to serialize between batch iterations; make them transient.",
            kinds: &["class_declaration"],
        }
    }

    fn check(&self, node: Node, ctx: &mut Ctx) {
        if !crate::rules::contains_ci(ctx.src, "stateful") {
            return;
        }
        let stateful = node.child_by_field_name("interfaces").is_some_and(|i| {
            let mut stateful = false;
            for_each_descendant(i, false, |t| {
                if t.kind() == "scoped_type_identifier"
                    && eq_ci_ws(ctx.text(t), "database.stateful")
                {
                    stateful = true;
                }
            });
            stateful
        });
        let Some(body) = node.child_by_field_name("body").filter(|_| stateful) else {
            return;
        };
        let mut c = body.walk();
        for f in body.named_children(&mut c) {
            if f.kind() != "field_declaration"
                || has_modifier(f, "static", ctx)
                || has_modifier(f, "transient", ctx)
            {
                continue;
            }
            let Some(ty) = f.child_by_field_name("type") else {
                continue;
            };
            let ty: String = ctx
                .text(ty)
                .chars()
                .filter(|c| !c.is_whitespace())
                .collect::<String>()
                .to_ascii_lowercase();
            if !RESULT_TYPES.iter().any(|r| ty.contains(r)) {
                continue;
            }
            let mut dc = f.walk();
            for d in f.children_by_field_name("declarator", &mut dc) {
                if let Some(name) = d.child_by_field_name("name") {
                    ctx.report(
                        name,
                        "Using stateful `Database.[x]Result` instance variables can cause \
                         serialization errors between successive batch iterations.",
                    );
                }
            }
        }
    }
}
