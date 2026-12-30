#![cfg(test)]

#[path = "asset.rs"]
mod asset;
#[path = "authoring_block_files.rs"]
mod authoring_block_files;
#[path = "authoring_block_names.rs"]
mod authoring_block_names;
#[path = "authoring_block_summaries.rs"]
mod authoring_block_summaries;
#[path = "authoring_build.rs"]
mod authoring_build;
#[path = "authoring_build_scaling.rs"]
mod authoring_build_scaling;
#[path = "authoring_catalog_index.rs"]
mod authoring_catalog_index;
#[path = "authoring_catalog_resolution.rs"]
mod authoring_catalog_resolution;
#[path = "authoring_catalog_summary.rs"]
mod authoring_catalog_summary;
#[path = "authoring_catalog_summary_corrections.rs"]
mod authoring_catalog_summary_corrections;
#[path = "authoring_changes.rs"]
mod authoring_changes;
#[path = "authoring_coverage.rs"]
mod authoring_coverage;
#[path = "authoring_dialogue_paths.rs"]
mod authoring_dialogue_paths;
#[path = "authoring_edit_cancellation.rs"]
mod authoring_edit_cancellation;
#[path = "authoring_edit_edges.rs"]
mod authoring_edit_edges;
#[path = "authoring_edit_query_sites.rs"]
mod authoring_edit_query_sites;
#[path = "authoring_edit_refusals.rs"]
mod authoring_edit_refusals;
#[path = "authoring_edits.rs"]
mod authoring_edits;
#[path = "authoring_fixture.rs"]
mod authoring_fixture;
#[path = "authoring_incremental_validation.rs"]
mod authoring_incremental_validation;
#[path = "authoring_input_equality.rs"]
mod authoring_input_equality;
#[path = "authoring_inputs_upgrade.rs"]
mod authoring_inputs_upgrade;
#[path = "authoring_lifecycle.rs"]
mod authoring_lifecycle;
#[path = "authoring_navigation.rs"]
mod authoring_navigation;
#[path = "authoring_presentation.rs"]
mod authoring_presentation;
#[path = "authoring_project_upgrade.rs"]
mod authoring_project_upgrade;
#[path = "authoring_queries.rs"]
mod authoring_queries;
#[path = "authoring_recording.rs"]
mod authoring_recording;
#[path = "authoring_recovery.rs"]
mod authoring_recovery;
#[path = "authoring_scene_paths.rs"]
mod authoring_scene_paths;
#[path = "authoring_schema_evidence.rs"]
mod authoring_schema_evidence;
#[path = "authoring_schema_freshness.rs"]
mod authoring_schema_freshness;
#[path = "authoring_schema_producer_contract.rs"]
mod authoring_schema_producer_contract;
#[path = "authoring_schema_queries.rs"]
mod authoring_schema_queries;
#[path = "authoring_schema_summary.rs"]
mod authoring_schema_summary;
#[path = "authoring_script.rs"]
mod authoring_script;
#[path = "authoring_snapshot.rs"]
mod authoring_snapshot;
#[path = "authoring_source_queries.rs"]
mod authoring_source_queries;
#[path = "authoring_stable_id_rename.rs"]
mod authoring_stable_id_rename;
#[path = "authoring_translation.rs"]
mod authoring_translation;
#[path = "captured_compile.rs"]
mod captured_compile;
#[path = "support/catalog_resolution.rs"]
mod catalog_resolution;
#[path = "catalogued_model.rs"]
mod catalogued_model;
#[path = "choice_visibility.rs"]
mod choice_visibility;
#[path = "condition_depth.rs"]
mod condition_depth;
#[path = "condition_nesting.rs"]
mod condition_nesting;
#[path = "fingerprint.rs"]
mod fingerprint;
#[path = "../../../tests/support/fixtures.rs"]
mod fixture_support;
#[path = "formatting.rs"]
mod formatting;
#[path = "generated_programs.rs"]
mod generated_programs;
#[path = "messagepack_compile.rs"]
mod messagepack_compile;
#[path = "model_compile.rs"]
mod model_compile;
#[path = "named_arguments.rs"]
mod named_arguments;
#[path = "names_refused_later.rs"]
mod names_refused_later;
#[path = "pot_extraction.rs"]
mod pot_extraction;
#[path = "schema_ingress.rs"]
mod schema_ingress;
#[path = "source_spans.rs"]
mod source_spans;
#[path = "spec_rejections.rs"]
mod spec_rejections;
#[path = "validation.rs"]
mod validation;
