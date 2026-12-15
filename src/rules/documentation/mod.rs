//! PMD category `documentation` (codes `AL8xx`).

use super::Rule;

mod apex_doc;

pub(crate) fn rules() -> Vec<&'static dyn Rule> {
    vec![&apex_doc::ApexDoc]
}
