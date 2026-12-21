#![cfg(test)]

#[path = "command_line.rs"]
mod command_line;
#[path = "editor_parity.rs"]
mod editor_parity;
#[path = "editor_parity_features.rs"]
mod editor_parity_features;
#[path = "stdio_cancellation.rs"]
mod stdio_cancellation;
#[path = "stdio_diagnostic_capacity.rs"]
mod stdio_diagnostic_capacity;
#[path = "stdio_failed_workspace.rs"]
mod stdio_failed_workspace;
#[path = "stdio_fixtures.rs"]
mod stdio_fixtures;
#[path = "stdio_incremental_sync.rs"]
mod stdio_incremental_sync;
#[path = "stdio_lifecycle.rs"]
mod stdio_lifecycle;
#[path = "stdio_manifest_schema.rs"]
mod stdio_manifest_schema;
#[path = "stdio_project_completeness.rs"]
mod stdio_project_completeness;
#[path = "stdio_project_scope.rs"]
mod stdio_project_scope;
#[path = "stdio_retired_schema_aliases.rs"]
mod stdio_retired_schema_aliases;
#[path = "stdio_schema_close.rs"]
mod stdio_schema_close;
#[path = "stdio_schema_retirement_reactivation.rs"]
mod stdio_schema_retirement_reactivation;
#[path = "stdio_schema_symlink.rs"]
mod stdio_schema_symlink;
#[path = "stdio_schema_target_retirement.rs"]
mod stdio_schema_target_retirement;
#[path = "stdio_shared_schema.rs"]
mod stdio_shared_schema;
#[path = "stdio_trace.rs"]
mod stdio_trace;
#[path = "stdio_watch_batch.rs"]
mod stdio_watch_batch;
#[path = "stdio_workspace_identity.rs"]
mod stdio_workspace_identity;
#[path = "support/mod.rs"]
mod support;
