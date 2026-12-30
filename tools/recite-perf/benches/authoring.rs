//! Compiler/schema, LSP and engine-shared import boundaries under the existing budgets.
#[path = "support/budget.rs"]
mod budget;
#[path = "support/project_build.rs"]
mod build;
#[path = "support/catalog.rs"]
mod catalog;
#[path = "support/change_report.rs"]
mod change_report;
#[path = "support/catalog_coverage.rs"]
mod coverage;
#[path = "support/fixture_check.rs"]
mod fixture_check;
#[path = "support/format.rs"]
mod format;
#[path = "support/hub_fixture.rs"]
mod hub_fixture;
#[path = "support/import_project.rs"]
mod import_project;
#[path = "support/lsp.rs"]
mod lsp;
#[path = "support/lsp_change.rs"]
mod lsp_change_support;
#[path = "support/lsp_watch.rs"]
mod lsp_watch;
#[path = "support/presentation.rs"]
mod presentation;
#[path = "support/scene_paths.rs"]
mod scene_paths;
#[path = "support/schema.rs"]
mod schema;
#[path = "support/schema_workspace.rs"]
mod schema_workspace;
#[path = "support/script.rs"]
mod script;
#[path = "support/session_moves.rs"]
mod session_moves;
#[path = "support/ui.rs"]
mod ui;
#[path = "support/untranslated.rs"]
mod untranslated;
use gungraun::{library_benchmark, library_benchmark_group, main};
use lsp_types::{CompletionResponse, GotoDefinitionResponse, Location, PublishDiagnosticsParams};
use recite_core::schema::{
    SchemaLoadReport, SchemaSource, SchemaSourceLoadReport, load_schema_manifest_str,
};
use std::hint::black_box;
use std::process::ExitCode;

const AUTHORING_INSTRUCTIONS_PERCENT: f64 = 20.0;
/// An edit's cost in the 400-file project, with room for longer paths. Working out each file's
/// project again costs several times this.
const EDIT_CEILING: u64 = 12_000_000;
const MULTI_SCENE_IMPORT_CEILING: u64 = 205_000_000;

#[library_benchmark(teardown=schema::validate_json)]
#[bench::declarations_100(args=(100),setup=schema::json)]
#[bench::declarations_1000(args=(1_000),setup=schema::json)]
fn json_schema(input: schema::Input) -> (schema::Input, SchemaLoadReport) {
    let result = load_schema_manifest_str("schema.json", &input.text);
    black_box((input, result))
}
#[library_benchmark(teardown=schema::validate_toml)]
#[bench::declarations_100(args=(100),setup=schema::toml)]
#[bench::declarations_1000(args=(1_000),setup=schema::toml)]
fn toml_schema(input: schema::Input) -> (schema::Input, SchemaSourceLoadReport) {
    let result = SchemaSource::load_str("schema.toml", &input.text);
    black_box((input, result))
}
#[library_benchmark(teardown=catalog::validate)]
#[bench::cold_100(args=(0),setup=catalog::prepare)]
#[bench::populated_10000(args=(10_000),setup=catalog::prepare)]
fn catalog_import(mut input: catalog::Import) -> catalog::Import {
    input
        .catalog
        .import_po(&input.locale, "incoming.po", &input.po)
        .unwrap_or_else(|error| panic!("valid import: {error}"));
    black_box(input)
}
#[library_benchmark(teardown=coverage::validate)]
#[bench::entries_100(args=(100),setup=coverage::prepare)]
#[bench::entries_1000(args=(1_000),setup=coverage::prepare)]
fn catalog_coverage(
    input: coverage::Input,
) -> (
    coverage::Input,
    recite_compiler::authoring::CatalogCoverageSummary,
) {
    let summary = coverage::summarize(&input);
    black_box((input, summary))
}
#[library_benchmark(teardown=lsp::validate_completion)]
#[bench::wide(args=(10),setup=lsp::prepare)]
#[bench::dense(args=(1_000),setup=lsp::prepare)]
fn lsp_completion(input: lsp::Input) -> (lsp::Input, Option<CompletionResponse>) {
    let result = input.driver.completion(&input.position);
    black_box((input, result))
}
#[library_benchmark(teardown=lsp::validate_definition)]
#[bench::wide(args=(10),setup=lsp::prepare)]
#[bench::dense(args=(1_000),setup=lsp::prepare)]
fn lsp_definition(input: lsp::Input) -> (lsp::Input, Option<GotoDefinitionResponse>) {
    let result = input.driver.definition(&input.position);
    black_box((input, result))
}
#[library_benchmark(teardown=lsp::validate_references)]
#[bench::wide(args=(10),setup=lsp::prepare)]
#[bench::dense(args=(1_000),setup=lsp::prepare)]
fn lsp_references(input: lsp::Input) -> (lsp::Input, Option<Vec<Location>>) {
    let result = input.driver.references(&input.position);
    black_box((input, result))
}
#[library_benchmark(teardown=lsp::validate_document_symbols)]
#[bench::wide(args=(10),setup=lsp::prepare)]
#[bench::dense(args=(1_000),setup=lsp::prepare)]
fn lsp_document_symbols(input: lsp::Input) -> (lsp::Input, serde_json::Value) {
    let result = input.driver.document_symbols(&input.document);
    black_box((input, result))
}
#[library_benchmark(teardown=lsp::validate_workspace_symbols)]
#[bench::wide(args=(10),setup=lsp::prepare)]
#[bench::dense(args=(1_000),setup=lsp::prepare)]
fn lsp_workspace_symbols(
    input: lsp::Input,
) -> (lsp::Input, Option<Vec<lsp_types::WorkspaceSymbol>>) {
    let result = input.driver.workspace_symbols(&input.target);
    black_box((input, result))
}
#[library_benchmark(teardown=lsp::validate_publication)]
#[bench::wide(args=(10),setup=lsp::prepare)]
#[bench::dense(args=(1_000),setup=lsp::prepare)]
fn lsp_publication(input: lsp::Input) -> (lsp::Input, Option<PublishDiagnosticsParams>) {
    let result = input.driver.diagnostics_publication(&input.document);
    black_box((input, result))
}
#[library_benchmark(teardown=schema_workspace::validate)]
#[bench::declarations_100(args=(100),setup=schema_workspace::prepare)]
#[bench::declarations_1000(args=(1_000),setup=schema_workspace::prepare)]
fn schema_workspace_fork(
    input: schema_workspace::Input,
) -> (
    schema_workspace::Input,
    recite_lsp::bench_support::LspBenchmarkDriver,
) {
    let fork = input.driver.fork();
    black_box((input, fork))
}
#[library_benchmark(teardown=ui::validate)]
#[bench::static_1000(setup=ui::static_labels)]
#[bench::parameters_1000(setup=ui::parameterized_labels)]
fn ui_labels(input: ui::Input) -> (ui::Input, Vec<String>) {
    black_box(ui::format(input))
}
#[library_benchmark(teardown=schema_workspace::validate_actions)]
#[bench::declarations_100(args=(100),setup=schema_workspace::prepare)]
#[bench::declarations_1000(args=(1_000),setup=schema_workspace::prepare)]
fn lsp_schema_actions(
    input: schema_workspace::Input,
) -> (
    schema_workspace::Input,
    Option<lsp_types::CodeActionResponse>,
) {
    black_box(schema_workspace::actions(input))
}
#[library_benchmark(teardown=schema_workspace::validate_change)]
#[bench::declarations_100(args=(100),setup=schema_workspace::prepare)]
#[bench::declarations_1000(args=(1_000),setup=schema_workspace::prepare)]
fn lsp_change_saved_schema(input: schema_workspace::Input) -> (schema_workspace::Input, usize) {
    black_box(schema_workspace::change(input))
}

#[library_benchmark(teardown=schema_workspace::validate_change)]
#[bench::declarations_100(args=(100),setup=schema_workspace::open_schema)]
#[bench::declarations_1000(args=(1_000),setup=schema_workspace::open_schema)]
fn lsp_change_open_schema(input: schema_workspace::Input) -> (schema_workspace::Input, usize) {
    black_box(schema_workspace::change(input))
}
#[library_benchmark(config=budget::limits(AUTHORING_INSTRUCTIONS_PERCENT,Some(EDIT_CEILING)),teardown=lsp_change_support::validate)]
#[bench::files_40(args=(40),setup=lsp_change_support::prepare)]
#[bench::files_400(args=(400),setup=lsp_change_support::prepare)]
fn lsp_change(mut input: lsp_change_support::Input) -> (lsp_change_support::Input, usize) {
    let count = input.driver.change_file(&input.document);
    black_box((input, count))
}
#[library_benchmark(teardown=lsp_watch::validate)]
#[bench::dialogue_40(args=(40),setup=lsp_watch::dialogue)]
#[bench::dialogue_400(args=(400),setup=lsp_watch::dialogue)]
#[bench::unrelated_40(args=(40),setup=lsp_watch::unrelated)]
#[bench::unrelated_400(args=(400),setup=lsp_watch::unrelated)]
fn lsp_watched_files(input: lsp_watch::Input) -> lsp_watch::Input {
    black_box(lsp_watch::change(input))
}
#[library_benchmark(teardown=format::validate)]
#[bench::beats_100(args=(100),setup=format::prepare)]
#[bench::beats_1000(args=(1_000),setup=format::prepare)]
fn format_document(input: format::Input) -> (format::Input, recite_parser::Formatted) {
    black_box(format::format(input))
}
#[library_benchmark(teardown=presentation::validate)]
#[bench::beats_100(args=(100),setup=presentation::prepare)]
#[bench::beats_1000(args=(1_000),setup=presentation::prepare)]
fn editor_presentation(input: presentation::Input) -> presentation::Presented {
    black_box(presentation::present(input))
}
#[library_benchmark(teardown=hub_fixture::validate)]
#[bench::visits_100(args=(100),setup=hub_fixture::prepare)]
#[bench::visits_1000(args=(1_000),setup=hub_fixture::prepare)]
fn fixture_run(input: hub_fixture::Input) -> hub_fixture::Ran {
    black_box(hub_fixture::run(input))
}
#[library_benchmark(teardown=build::validate)]
#[bench::files_40(args=(40),setup=build::prepare)]
#[bench::files_400(args=(400),setup=build::prepare)]
fn project_build(input: build::Input) -> build::Built {
    black_box(build::run(input))
}
#[library_benchmark(teardown=change_report::validate)]
#[bench::scenes_10(args=(10, 8, change_report::Revision::Reworded),setup=change_report::prepare)]
#[bench::scenes_100(args=(100, 8, change_report::Revision::Reworded),setup=change_report::prepare)]
#[bench::unchanged_100(args=(100, 8, change_report::Revision::Unchanged),setup=change_report::prepare)]
#[bench::long_blocks_10(args=(10, 400, change_report::Revision::Reworded),setup=change_report::prepare)]
fn dialogue_change_report(input: change_report::Input) -> change_report::Compared {
    black_box(change_report::run(input))
}
#[library_benchmark(teardown=script::validate)]
#[bench::blocks_100(args=(100, 8),setup=script::prepare)]
#[bench::blocks_1000(args=(1000, 8),setup=script::prepare)]
fn dialogue_script(input: script::Input) -> script::Read {
    black_box(script::run(input))
}

#[library_benchmark(teardown=untranslated::validate)]
#[bench::blocks_100(args=(100,10),setup=untranslated::prepare)]
#[bench::blocks_1000(args=(1_000,10),setup=untranslated::prepare)]
fn untranslated_text(
    input: untranslated::Input,
) -> (untranslated::Input, Vec<recite_core::Diagnostic>) {
    black_box(untranslated::run(input))
}
#[library_benchmark(teardown=fixture_check::validate)]
#[bench::scenes_100(args=(100),setup=fixture_check::prepare)]
#[bench::scenes_300(args=(300),setup=fixture_check::prepare)]
fn fixture_choices(
    input: fixture_check::Input,
) -> (fixture_check::Input, Vec<recite_core::Diagnostic>) {
    black_box(fixture_check::run(input))
}
#[library_benchmark(teardown=scene_paths::validate)]
#[bench::topics_10(args=(10),setup=scene_paths::hub)]
#[bench::topics_100(args=(100),setup=scene_paths::hub)]
#[bench::optional_250(args=(250),setup=scene_paths::optional)]
#[bench::scenes_10(args=(10),setup=scene_paths::separate)]
#[bench::scenes_100(args=(100),setup=scene_paths::separate)]
fn scene_reach(input: scene_paths::Input) -> scene_paths::Explored {
    black_box(scene_paths::run(input))
}
#[library_benchmark(teardown=session_moves::validate)]
#[bench::files_40(args=(40),setup=session_moves::prepare)]
#[bench::files_400(args=(400),setup=session_moves::prepare)]
fn session_reload(input: session_moves::Input) -> session_moves::Moved {
    black_box(session_moves::run(input))
}

// Without a terminal, CLI help probes the screen size with tput. Tracing those
// probes splits the import's whole-process DHAT log into PID-specific files.
#[library_benchmark(
    config = gungraun::LibraryBenchmarkConfig::default()
        .valgrind_args(["--child-silent-after-fork=yes", "--trace-children-skip=*/tput"]),
    teardown = import_project::validate
)]
#[bench::single_scene(args=(1),setup=import_project::prepare)]
#[bench::multi_scene(args=(12),setup=import_project::prepare,config=budget::limits(AUTHORING_INSTRUCTIONS_PERCENT,Some(MULTI_SCENE_IMPORT_CEILING)))]
fn project_import(mut input: import_project::Input) -> (import_project::Input, ExitCode) {
    let status = recite_cli::run(std::mem::take(&mut input.args));
    black_box((input, status))
}

library_benchmark_group!(name=authoring_workflows;config=budget::budget(AUTHORING_INSTRUCTIONS_PERCENT);benchmarks=json_schema,toml_schema,catalog_import,catalog_coverage,lsp_completion,lsp_definition,lsp_references,lsp_document_symbols,lsp_workspace_symbols,lsp_publication,schema_workspace_fork,ui_labels,lsp_schema_actions,lsp_change_saved_schema,lsp_change_open_schema,lsp_change,project_build,format_document,editor_presentation,fixture_run,dialogue_change_report,dialogue_script,untranslated_text,fixture_choices,scene_reach,session_reload,lsp_watched_files,project_import);
main!(library_benchmark_groups = authoring_workflows);
