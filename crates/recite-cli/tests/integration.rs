#![cfg(test)]

#[path = "articy_import.rs"]
mod articy_import;
#[path = "assign_ids.rs"]
mod assign_ids;
#[cfg(feature = "bench")]
#[path = "bench.rs"]
mod bench;
#[path = "block_rename.rs"]
mod block_rename;
#[path = "broken_pipe.rs"]
mod broken_pipe;
#[path = "byte_order_mark.rs"]
mod byte_order_mark;
#[path = "catalog_review.rs"]
mod catalog_review;
#[path = "check_ids_since.rs"]
mod check_ids_since;
#[path = "compile_extract.rs"]
mod compile_extract;
#[path = "compile_project.rs"]
mod compile_project;
#[path = "completions.rs"]
mod completions;
#[path = "condition_nesting.rs"]
mod condition_nesting;
#[path = "coverage.rs"]
mod coverage;
#[path = "coverage_proofs.rs"]
mod coverage_proofs;
#[path = "coverage_scenes.rs"]
mod coverage_scenes;
#[path = "dialogue_locale.rs"]
mod dialogue_locale;
#[path = "dialogue_locale_errors.rs"]
mod dialogue_locale_errors;
#[path = "dialogue_locale_markup.rs"]
mod dialogue_locale_markup;
#[path = "dialogue_locale_provenance.rs"]
mod dialogue_locale_provenance;
#[path = "dialogue_private_locale.rs"]
mod dialogue_private_locale;
#[path = "documented_examples.rs"]
mod documented_examples;
#[path = "explain.rs"]
mod explain;
#[path = "export_game_code.rs"]
mod export_game_code;
#[path = "fixture_lists.rs"]
mod fixture_lists;
#[path = "fmt.rs"]
mod fmt;
#[path = "help.rs"]
mod help;
#[path = "import_assets.rs"]
mod import_assets;
#[path = "import_game_code.rs"]
mod import_game_code;
#[path = "import_projects.rs"]
mod import_projects;
#[path = "import_unconverted.rs"]
mod import_unconverted;
#[path = "ink_export.rs"]
mod ink_export;
#[path = "json_export.rs"]
mod json_export;
#[path = "lsp.rs"]
mod lsp;
#[path = "migration.rs"]
mod migration;
#[path = "named_arguments.rs"]
mod named_arguments;
#[path = "names_in_any_script.rs"]
mod names_in_any_script;
#[path = "names_refused_later.rs"]
mod names_refused_later;
#[path = "new_project.rs"]
mod new_project;
#[path = "play_project.rs"]
mod play_project;
#[path = "play_record.rs"]
mod play_record;
#[path = "preview_driver.rs"]
mod preview_driver;
#[path = "preview_errors.rs"]
mod preview_errors;
#[path = "project.rs"]
mod project;
#[path = "project_authoring.rs"]
mod project_authoring;
#[path = "project_export.rs"]
mod project_export;
#[path = "project_inputs.rs"]
mod project_inputs;
#[path = "project_io.rs"]
mod project_io;
#[path = "project_upgrade.rs"]
mod project_upgrade;
#[path = "prose_check.rs"]
mod prose_check;
#[path = "publish_conversion.rs"]
mod publish_conversion;
#[path = "recording_handoff.rs"]
mod recording_handoff;
#[path = "rename_ids.rs"]
mod rename_ids;
#[path = "report.rs"]
mod report;
#[path = "run_output.rs"]
mod run_output;
#[path = "run_project.rs"]
mod run_project;
#[path = "runtime.rs"]
mod runtime;
#[path = "save_commands.rs"]
mod save_commands;
#[path = "scale_stress.rs"]
mod scale_stress;
#[path = "schema_bindings.rs"]
mod schema_bindings;
#[path = "schema_export.rs"]
mod schema_export;
#[path = "schema_inspection.rs"]
mod schema_inspection;
#[path = "script_export.rs"]
mod script_export;
#[path = "structured_command.rs"]
mod structured_command;
#[path = "structured_validate.rs"]
mod structured_validate;
#[path = "structured_watch.rs"]
mod structured_watch;
#[path = "support/mod.rs"]
mod support;
#[path = "trace_metrics.rs"]
mod trace_metrics;
#[path = "twee_export.rs"]
mod twee_export;
#[path = "unreadable_files.rs"]
mod unreadable_files;
#[path = "upgrade_asset.rs"]
mod upgrade_asset;
#[path = "upgrade_auto.rs"]
mod upgrade_auto;
#[path = "upgrade_host_rust.rs"]
mod upgrade_host_rust;
#[path = "upgrade_playback.rs"]
mod upgrade_playback;
#[path = "user_config.rs"]
mod user_config;
#[path = "validate_checks.rs"]
mod validate_checks;
#[path = "watch_build_adapter.rs"]
mod watch_build_adapter;
#[path = "watch_build_authority.rs"]
mod watch_build_authority;
#[path = "watch_build_publisher.rs"]
mod watch_build_publisher;
#[path = "watch_build_publisher_safety.rs"]
mod watch_build_publisher_safety;
#[path = "watch_schema_containment.rs"]
mod watch_schema_containment;
#[path = "watch_stress.rs"]
mod watch_stress;
#[path = "yarn_export.rs"]
mod yarn_export;
