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
    extended: HashSet<String>,
}

impl Graph {
    pub(crate) fn record(&mut self, root: Node, ctx: &Ctx, methods: bool) {
        let mut cursor = root.walk();
        for ty in root.named_children(&mut cursor) {
            if TYPE_DECLS.contains(&ty.kind())
                && let Some(name) = name_of(ty, ctx)
            {
                let owner = name.to_ascii_lowercase();
                self.declarations
                    .entry(owner.clone())
                    .and_modify(|unique| *unique = false)
                    .or_insert(true);
                if methods {
                    self.calls.record(ty, &owner, ctx);
                }
            }
        }
    }

    pub(crate) fn merge(&mut self, other: Self) {
        self.calls.merge(other.calls);
        for (name, unique) in other.declarations {
            self.declarations
                .entry(name)
                .and_modify(|v| *v = false)
                .or_insert(unique);
        }
    }

    pub(crate) fn finish(&mut self, parents: &HashMap<String, Vec<String>>) {
        self.calls.finish(&self.declarations);
        self.extended.extend(parents.values().flatten().cloned());
    }
}
