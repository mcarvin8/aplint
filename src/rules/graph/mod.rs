//! Opt-in Apex project checks. Keep graph-specific facts out of default scans.
use super::prelude::*;
use std::collections::{HashMap, HashSet};

mod avoid_database_operation_in_loop;
mod avoid_multiple_mass_schema_lookups;
mod calls;
mod unimplemented_type;

pub(super) fn rules() -> [&'static dyn Rule; 3] {
    [
        &unimplemented_type::UnimplementedType,
        &avoid_database_operation_in_loop::AvoidDatabaseOperationInLoop,
        &avoid_multiple_mass_schema_lookups::AvoidMultipleMassSchemaLookups,
    ]
}

#[derive(Default, Clone, PartialEq)]
pub(crate) struct Graph {
    declarations: HashMap<String, bool>,
    calls: calls::Calls,
    // Keep enclosing class names here. The general Apex dependency index
    // intentionally reduces user types to their simple names.
    bases: Vec<(Option<String>, String)>,
    extended: HashSet<String>,
}

fn qualified(ty: Node, ctx: &Ctx) -> Option<String> {
    let name = name_of(ty, ctx)?.to_ascii_lowercase();
    let Some(outer) = ancestors(ty).find(|n| TYPE_DECLS.contains(&n.kind())) else {
        return Some(name);
    };
    Some(format!(
        "{}.{}",
        name_of(outer, ctx)?.to_ascii_lowercase(),
        name
    ))
}

impl Graph {
    pub(crate) fn record(&mut self, root: Node, ctx: &Ctx, methods: bool) {
        let mut cursor = root.walk();
        for ty in root
            .named_children(&mut cursor)
            .filter(|n| TYPE_DECLS.contains(&n.kind()))
        {
            let Some(owner) = qualified(ty, ctx) else {
                continue;
            };
            self.record_type(ty, ctx, &owner, None);
            if methods {
                self.calls.record(ty, &owner, ctx);
            }
            if let Some(body) = ty.child_by_field_name("body") {
                let mut c = body.walk();
                for nested in body
                    .named_children(&mut c)
                    .filter(|n| TYPE_DECLS.contains(&n.kind()))
                {
                    if let Some(name) = qualified(nested, ctx) {
                        self.record_type(nested, ctx, &name, Some(&owner));
                    }
                }
            }
        }
    }

    fn record_type(&mut self, ty: Node, ctx: &Ctx, name: &str, scope: Option<&str>) {
        self.declarations
            .entry(name.to_owned())
            .and_modify(|v| *v = false)
            .or_insert(true);
        let mut cursor = ty.walk();
        for part in ty.named_children(&mut cursor) {
            if !matches!(
                part.kind(),
                "interfaces" | "extends_interfaces" | "superclass"
            ) {
                continue;
            }
            let mut add = |node| {
                let base = ctx
                    .text(node)
                    .split('<')
                    .next()
                    .unwrap_or_default()
                    .replace(char::is_whitespace, "")
                    .to_ascii_lowercase();
                self.bases.push((scope.map(str::to_owned), base));
            };
            let mut fields = part.walk();
            for item in part.named_children(&mut fields).filter(|n| !is_comment(*n)) {
                if item.kind() == "type_list" {
                    let mut c = item.walk();
                    for base in item.named_children(&mut c).filter(|n| !is_comment(*n)) {
                        add(base);
                    }
                } else {
                    add(item);
                }
            }
        }
    }

    pub(crate) fn merge(&mut self, other: Self) {
        self.calls.merge(other.calls);
        self.bases.extend(other.bases);
        for (name, unique) in other.declarations {
            self.declarations
                .entry(name)
                .and_modify(|v| *v = false)
                .or_insert(unique);
        }
    }

    pub(crate) fn finish(&mut self) {
        self.calls.finish(&self.declarations);
        self.extended = self
            .bases
            .iter()
            .map(|(scope, base)| {
                scope
                    .as_ref()
                    .map(|outer| format!("{outer}.{base}"))
                    .filter(|local| self.declarations.contains_key(local))
                    .unwrap_or_else(|| base.clone())
            })
            .collect();
    }
}
