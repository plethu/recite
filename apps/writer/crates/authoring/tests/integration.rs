#![cfg(test)]

/// A find query that names no speakers.
pub(crate) fn query(text: &str) -> recite_writer_model::SearchQuery {
    recite_writer_model::SearchQuery::new(text, &recite_writer_model::SpeakerNames::default())
}

#[path = "authoring.rs"]
mod authoring;
#[path = "block_selection.rs"]
mod block_selection;
#[path = "cancellation.rs"]
mod cancellation;
#[path = "completion.rs"]
mod completion;
#[path = "completion_snapshots.rs"]
mod completion_snapshots;
#[path = "coverage.rs"]
mod coverage;
#[path = "diagnostic_snapshot.rs"]
mod diagnostic_snapshot;
#[path = "draft_snapshots.rs"]
mod draft_snapshots;
#[path = "examples.rs"]
mod examples;
#[path = "flow.rs"]
mod flow;
#[path = "flow_graphs.rs"]
mod flow_graphs;
#[path = "localisation.rs"]
mod localisation;
#[path = "opening.rs"]
mod opening;
#[path = "passage_snapshots.rs"]
mod passage_snapshots;
#[path = "performance_contracts.rs"]
mod performance_contracts;
#[path = "prepared_history.rs"]
mod prepared_history;
#[path = "prepared_navigation.rs"]
mod prepared_navigation;
#[path = "prepared_preview.rs"]
mod prepared_preview;
#[path = "prepared_projections.rs"]
mod prepared_projections;
#[path = "prepared_prose.rs"]
mod prepared_prose;
#[path = "prepared_source.rs"]
mod prepared_source;
#[path = "prepared_structure.rs"]
mod prepared_structure;
#[path = "preview_bindings.rs"]
mod preview_bindings;
#[path = "preview_locale.rs"]
mod preview_locale;
#[path = "preview_requests.rs"]
mod preview_requests;
#[path = "project.rs"]
mod project;
#[path = "prose_projections.rs"]
mod prose_projections;
#[path = "rename.rs"]
mod rename;
#[path = "rule_staging.rs"]
mod rule_staging;
#[path = "rule_structure.rs"]
mod rule_structure;
#[path = "rules.rs"]
mod rules;
#[path = "scalability.rs"]
mod scalability;
#[path = "script.rs"]
mod script;
#[path = "script_newlines.rs"]
mod script_newlines;
#[path = "search_navigation.rs"]
mod search_navigation;
#[path = "search_retention.rs"]
mod search_retention;
#[path = "source_repair.rs"]
mod source_repair;
#[path = "source_replacement.rs"]
mod source_replacement;
#[path = "source_validation.rs"]
mod source_validation;
#[path = "structure.rs"]
mod structure;
