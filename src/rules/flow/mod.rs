//! Category `flow` (codes `AL7xx`): rules for flow metadata, named after
//! Salesforce Code Analyzer's Flow Scanner rules. Lightning Flow Scanner's
//! names and ids for the same checks select them too ([`aliases`]).
//!
//! Severities follow Code Analyzer's: Critical and High are errors, Moderate
//! warnings, Low info.

use super::Rule;

mod default_copy;
mod hardcoded_id;
mod missing_description;
mod missing_fault_handler;
mod missing_next_value_connector;
mod trigger_entry_criteria;

pub(crate) fn rules() -> Vec<&'static dyn Rule> {
    vec![
        &default_copy::DefaultCopy,
        &hardcoded_id::HardcodedId,
        &missing_description::MissingDescription,
        &missing_fault_handler::MissingFaultHandler,
        &missing_next_value_connector::MissingNextValueConnector,
        &trigger_entry_criteria::TriggerEntryCriteria,
    ]
}

/// Codes for Code Analyzer's Flow Scanner rules, with Lightning Flow
/// Scanner's rule names and ids for the same checks. Codes are reserved here
/// before their rules are implemented, so they never change.
const ALIASES: &[(&str, &[&str])] = &[
    // CyclicSubflow
    ("AL701", &[]),
    // DbInLoop
    (
        "AL702",
        &[
            "DMLStatementInLoop",
            "dml-in-loop",
            "SOQLQueryInLoop",
            "soql-in-loop",
        ],
    ),
    // DefaultCopy
    ("AL703", &["CopyAPIName", "unclear-api-naming"]),
    // HardcodedId
    ("AL704", &["hardcoded-id"]),
    // MissingDescription
    (
        "AL705",
        &[
            "FlowDescription",
            "missing-flow-description",
            "MissingMetadataDescription",
            "missing-metadata-description",
        ],
    ),
    // MissingFaultHandler
    ("AL706", &["MissingFaultPath", "missing-fault-path"]),
    // MissingNextValueConnector
    ("AL707", &[]),
    // PreventPassingUserDataIntoElementWithSharing
    ("AL708", &[]),
    // PreventPassingUserDataIntoElementWithoutSharing
    ("AL709", &[]),
    // SameRecordUpdate
    (
        "AL710",
        &["RecursiveAfterUpdate", "recursive-record-update"],
    ),
    // TriggerCallout
    ("AL711", &[]),
    // TriggerEntryCriteria
    (
        "AL712",
        &[
            "MissingFilterRecordTrigger",
            "missing-record-trigger-filter",
        ],
    ),
    // TriggerWaitEvent
    ("AL713", &[]),
    // UnreachableElement
    ("AL714", &["UnconnectedElement", "unreachable-element"]),
    // UnusedResource
    ("AL715", &["UnusedVariable", "unused-variable"]),
];

/// Other names that select the rule with this code.
pub(crate) fn aliases(code: &str) -> &'static [&'static str] {
    ALIASES
        .iter()
        .find(|(c, _)| *c == code)
        .map_or(&[], |(_, a)| a)
}
