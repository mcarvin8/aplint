//! Lightning Locker tables adapted from @salesforce/eslint-plugin-aura 3.0.0.
//! See THIRD-PARTY-NOTICES.txt for Salesforce and Google notices.
use super::{DOCUMENT, INTRINSICS, Meta, Rule, WINDOW};
use serde_json::Value;
use std::sync::LazyLock;

type Hit = (u32, &'static Meta, String);

static DOM: LazyLock<Value> =
    LazyLock::new(|| serde_json::from_str(include_str!("document.json")).unwrap());
static ECMASCRIPT: LazyLock<Value> =
    LazyLock::new(|| serde_json::from_str(include_str!("intrinsics.json")).unwrap());
static BLOCKED: LazyLock<Vec<&str>> =
    LazyLock::new(|| serde_json::from_str(include_str!("window.json")).unwrap());

pub(super) struct Checks {
    window: bool,
    document: bool,
    intrinsics: bool,
}

impl Checks {
    pub(super) fn new(rules: &[&dyn Rule]) -> Self {
        let selected = |code| rules.iter().any(|r| r.meta().code == code);
        Self {
            window: selected(WINDOW.0.code),
            document: selected(DOCUMENT.0.code),
            intrinsics: selected(INTRINSICS.0.code),
        }
    }

    pub(super) fn enabled(&self) -> bool {
        self.window || self.document || self.intrinsics
    }

    pub(super) fn blocked(&self, name: &str) -> bool {
        self.window && BLOCKED.binary_search(&name).is_ok()
    }

    pub(super) fn validate<'s>(
        &self,
        root: &str,
        path: impl Iterator<Item = Option<&'s str>>,
        pos: u32,
    ) -> Option<Hit> {
        let (rule, mut entry) = if self.document && root == "document" {
            (&DOCUMENT, &*DOM)
        } else if self.intrinsics {
            (&INTRINSICS, ECMASCRIPT.get(root)?)
        } else {
            return None;
        };
        for key in path {
            // Wildcards and empty objects leave descendants unrestricted.
            if entry == "*" || entry.as_object().is_some_and(|map| map.is_empty()) {
                return None;
            }
            let Some(name) = key else {
                return Some((
                    pos,
                    rule.0,
                    format!("Use dot notation for {root} members under Lightning Locker."),
                ));
            };
            if entry == true && matches!(name, "apply" | "call") {
                return None;
            }
            let Some(next) = entry.get(name) else {
                return Some((
                    pos,
                    rule.0,
                    format!("Lightning Locker does not support '{name}' on this {root} API."),
                ));
            };
            entry = next;
        }
        None
    }
}

pub(super) fn window_hit(pos: u32, name: &str) -> Hit {
    (
        pos,
        WINDOW.0,
        format!("Lightning Locker blocks the window API '{name}'."),
    )
}
