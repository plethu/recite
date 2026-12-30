#![cfg(test)]

#[path = "adapter_conformance.rs"]
mod adapter_conformance;
#[path = "declared_inputs.rs"]
mod declared_inputs;
#[path = "generated_programs.rs"]
mod generated_programs;
#[path = "interpolation.rs"]
mod interpolation;
#[path = "interpolation_rendering.rs"]
mod interpolation_rendering;
#[path = "legacy_interpolation_snapshot.rs"]
mod legacy_interpolation_snapshot;
#[path = "module_layers.rs"]
mod module_layers;
#[path = "plural_bindings.rs"]
mod plural_bindings;
#[path = "plural_count_reuse.rs"]
mod plural_count_reuse;
#[path = "preview.rs"]
mod preview;
#[path = "preview_boundaries.rs"]
mod preview_boundaries;
#[path = "preview_choice_acceptance.rs"]
mod preview_choice_acceptance;
#[path = "preview_effects.rs"]
mod preview_effects;
#[path = "preview_localisation.rs"]
mod preview_localisation;
#[path = "preview_localisation_fallback.rs"]
mod preview_localisation_fallback;
#[path = "preview_lookup_history.rs"]
mod preview_lookup_history;
#[path = "preview_replacement_revision.rs"]
mod preview_replacement_revision;
#[path = "preview_snapshot.rs"]
mod preview_snapshot;
#[path = "preview_snapshot_availability.rs"]
mod preview_snapshot_availability;
#[path = "preview_snapshot_codec_contract.rs"]
mod preview_snapshot_codec_contract;
#[path = "preview_snapshot_projection.rs"]
mod preview_snapshot_projection;
#[path = "preview_state_history.rs"]
mod preview_state_history;
#[path = "support/preview.rs"]
mod preview_support;
#[path = "preview_traversal_path.rs"]
mod preview_traversal_path;
#[path = "resume_across_revisions.rs"]
mod resume_across_revisions;
#[path = "save_impact.rs"]
mod save_impact;
#[path = "session_history.rs"]
mod session_history;
#[path = "session_properties.rs"]
mod session_properties;
#[path = "session_serialization.rs"]
mod session_serialization;
#[path = "session_transaction.rs"]
mod session_transaction;
#[path = "support/shared.rs"]
mod shared_support;
#[path = "team_project.rs"]
mod team_project;
#[path = "traversal.rs"]
mod traversal;
#[path = "visit_history.rs"]
mod visit_history;
