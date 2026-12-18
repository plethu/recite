#![cfg(test)]

#[path = "ast.rs"]
mod ast;
#[path = "availability_bindings_contract.rs"]
mod availability_bindings_contract;
#[path = "compiled_messagepack.rs"]
mod compiled_messagepack;
#[path = "compiled_model.rs"]
mod compiled_model;
#[path = "compiled_payload_identity.rs"]
mod compiled_payload_identity;
#[path = "diagnostic_contract.rs"]
mod diagnostic_contract;
#[path = "diagnostic_explanations.rs"]
mod diagnostic_explanations;
#[path = "diagnostic_presentation.rs"]
mod diagnostic_presentation;
#[path = "document_key.rs"]
mod document_key;
#[path = "interpolation.rs"]
mod interpolation;
#[path = "model.rs"]
mod model;
#[path = "native_schema.rs"]
mod native_schema;
#[path = "plural_properties.rs"]
mod plural_properties;
#[path = "po.rs"]
mod po;
#[path = "po_context_rename.rs"]
mod po_context_rename;
#[path = "po_diagnostics.rs"]
mod po_diagnostics;
#[path = "po_edge_cases.rs"]
mod po_edge_cases;
#[path = "po_markup.rs"]
mod po_markup;
#[path = "po_refresh.rs"]
mod po_refresh;
#[path = "po_review.rs"]
mod po_review;
#[path = "po_updates.rs"]
mod po_updates;
#[path = "pot_format.rs"]
mod pot_format;
#[path = "producer_identity.rs"]
mod producer_identity;
#[path = "project_diagnostics.rs"]
mod project_diagnostics;
#[path = "project_format.rs"]
mod project_format;
#[path = "project_freshness_diagnostics.rs"]
mod project_freshness_diagnostics;
#[path = "project_spans.rs"]
mod project_spans;
#[path = "project_test_support/mod.rs"]
mod project_test_support;
#[path = "projection_literals.rs"]
mod projection_literals;
#[path = "projection_sources.rs"]
mod projection_sources;
#[path = "recording.rs"]
mod recording;
#[path = "remaining_diagnostic_contract.rs"]
mod remaining_diagnostic_contract;
#[path = "schema_edit_properties.rs"]
mod schema_edit_properties;
#[path = "schema_export.rs"]
mod schema_export;
#[path = "schema_manifest.rs"]
mod schema_manifest;
#[path = "schema_projection_order.rs"]
mod schema_projection_order;
#[path = "schema_source_toml.rs"]
mod schema_source_toml;
#[path = "source_id.rs"]
mod source_id;
#[path = "source_line_index.rs"]
mod source_line_index;
#[path = "spelling.rs"]
mod spelling;
#[path = "support/mod.rs"]
mod support;
