use std::fs;
use std::path::{Path, PathBuf};
use std::time::Duration;

use notify::event::{AccessKind, AccessMode};
use notify::{Event, EventKind};
use recite_compiler::authoring::BuildTelemetry;
use recite_core::compiled::decode_compiled_dialogue_messagepack;
use tempfile::TempDir;

use super::build::{BuildStatus, build_once as build_once_with_messages};
use super::events::WatchState;
use crate::error::CliError;
use crate::i18n::{Messages, UiLocale};

/// Reports one build as the human watch loop does, without colour.
pub(crate) fn report_build_result(
    stderr: &mut dyn std::io::Write,
    result: Result<BuildStatus, crate::error::CliError>,
    messages: &crate::i18n::Messages,
) -> Result<(), crate::error::CliError> {
    super::StatusLine::new(crate::ink::Ink::default()).report(stderr, result, messages)
}

#[path = "tests/discovery_truth/tests.rs"]
mod discovery_truth;

fn build_once(state: &mut WatchState, stderr: &mut Vec<u8>) -> Result<BuildStatus, CliError> {
    let messages = Messages::load(&UiLocale::default()).expect("messages");
    build_once_with_messages(state, stderr, &messages)
}

fn write_file(root: &Path, name: &str, source: &str) -> PathBuf {
    let path = root.join(name);
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).expect("create parent");
    }
    fs::write(&path, source).expect("write file");
    fs::canonicalize(path).expect("canonical path")
}

fn write_project(root: &Path) {
    write_file(
        root,
        "recite.project.toml",
        r#"format_version = 1

[[scenes]]
id = "scene.start"
asset = "compiled/dialogue.recitec"
block = "start"
participants = ["hazel"]
"#,
    );
}

fn write_project_with_schema(root: &Path) {
    write_file(
        root,
        "recite.project.toml",
        r#"format_version = 1

[project]
schema = "schema.json"

[[scenes]]
id = "scene.start"
asset = "compiled/dialogue.recitec"
block = "start"
participants = ["hazel"]
"#,
    );
}

fn valid_source() -> &'static str {
    ":: start default speaker=hazel\n> @ffee6p8\n  Hello.\n-> END\n"
}
#[test]
fn build_once_writes_manifest_assets_from_project_sources() {
    let temp = TempDir::new().expect("tempdir");
    write_project(temp.path());
    write_file(temp.path(), "dialogue/main.recite", valid_source());

    let mut stderr = Vec::new();
    let mut state = WatchState::new(temp.path().to_owned());
    let status = build_once(&mut state, &mut stderr).expect("build");

    assert_eq!(
        status,
        BuildStatus::Fresh {
            asset_count: 1,
            telemetry: BuildTelemetry::none(),
        }
    );
    let asset = fs::read(temp.path().join("compiled/dialogue.recitec")).expect("asset");
    let asset = decode_compiled_dialogue_messagepack(&asset).expect("decode asset");
    assert_eq!(asset.header.asset_id.as_str(), "compiled/dialogue.recitec");
    assert_eq!(
        asset.header.source_map_id.as_str(),
        "compiled/dialogue.recitec.map"
    );
    assert_eq!(String::from_utf8(stderr).expect("stderr"), "");
}
#[test]
fn duplicate_manifest_asset_paths_are_built_once() {
    let temp = TempDir::new().expect("tempdir");
    write_file(
        temp.path(),
        "recite.project.toml",
        r#"format_version = 1

[[scenes]]
id = "scene.start"
asset = "compiled/shared.recitec"
block = "start"
participants = ["hazel"]

[[scenes]]
id = "scene.also_start"
asset = "compiled/shared.recitec"
block = "start"
participants = ["hazel"]
"#,
    );
    write_file(temp.path(), "dialogue/main.recite", valid_source());

    let mut stderr = Vec::new();
    let mut state = WatchState::new(temp.path().to_owned());
    let status = build_once(&mut state, &mut stderr).expect("build");

    assert_eq!(
        status,
        BuildStatus::Fresh {
            asset_count: 1,
            telemetry: BuildTelemetry::none(),
        }
    );
    assert!(temp.path().join("compiled/shared.recitec").is_file());
}
#[test]
fn initial_build_resolves_project_relative_cross_file_targets() {
    let temp = TempDir::new().expect("tempdir");
    write_project(temp.path());
    write_file(
        temp.path(),
        "src/first.recite",
        ":: start default speaker=hazel\n-> src/second.recite::finish\n",
    );
    write_file(
        temp.path(),
        "src/second.recite",
        ":: finish speaker=hazel\n> @rthh7ab\n  Finished.\n-> END\n",
    );

    let mut stderr = Vec::new();
    let aliased_root = temp.path().join("src/..");
    let mut state = WatchState::new(aliased_root);
    let status = build_once(&mut state, &mut stderr).expect("build");

    assert_eq!(
        status,
        BuildStatus::Fresh {
            asset_count: 1,
            telemetry: BuildTelemetry::none(),
        }
    );
    assert!(temp.path().join("compiled/dialogue.recitec").is_file());
    assert_eq!(String::from_utf8(stderr).expect("stderr"), "");
}

#[test]
fn invalid_source_reports_diagnostics_without_overwriting_existing_asset() {
    let temp = TempDir::new().expect("tempdir");
    write_project(temp.path());
    write_file(temp.path(), "dialogue/main.recite", valid_source());

    let mut state = WatchState::new(temp.path().to_owned());
    let mut stderr = Vec::new();
    build_once(&mut state, &mut stderr).expect("initial build");
    let asset = temp.path().join("compiled/dialogue.recitec");
    let original = fs::read(&asset).expect("asset");

    write_file(
        temp.path(),
        "dialogue/main.recite",
        ":: start default\n> \n",
    );
    let mut stderr = Vec::new();
    let status = build_once(&mut state, &mut stderr).expect("invalid build");

    assert_eq!(
        status,
        BuildStatus::Diagnostics {
            telemetry: BuildTelemetry::none(),
        }
    );
    assert_eq!(fs::read(asset).expect("asset unchanged"), original);
    let stderr = String::from_utf8(stderr).expect("stderr");
    assert!(stderr.contains("RECITE_"));
}

#[test]
fn invalid_schema_reports_diagnostics_without_overwriting_existing_asset() {
    let temp = TempDir::new().expect("tempdir");
    write_project(temp.path());
    write_file(temp.path(), "dialogue/main.recite", valid_source());

    let mut state = WatchState::new(temp.path().to_owned());
    let mut stderr = Vec::new();
    build_once(&mut state, &mut stderr).expect("initial build");
    let asset = temp.path().join("compiled/dialogue.recitec");
    let original = fs::read(&asset).expect("asset");

    write_project_with_schema(temp.path());
    write_file(temp.path(), "schema.json", r#"{"schema_version":"one"}"#);
    let mut stderr = Vec::new();
    let status = build_once(&mut state, &mut stderr).expect("invalid schema build");

    assert_eq!(
        status,
        BuildStatus::Diagnostics {
            telemetry: BuildTelemetry::none(),
        }
    );
    assert_eq!(fs::read(asset).expect("asset unchanged"), original);
    let stderr = String::from_utf8(stderr).expect("stderr");
    assert!(stderr.contains("RECITE_SCHEMA"));
}

#[test]
fn a_schema_change_updates_the_bindings_without_waking_watch_again() {
    let temp = TempDir::new().expect("tempdir");
    write_project_with_schema(temp.path());
    let manifest = temp.path().join("recite.project.toml");
    let settings = fs::read_to_string(&manifest).expect("reads the manifest");
    let bindings = "\n[bindings.unity]\npath = \"dialogue/Calls.cs\"\n";
    fs::write(&manifest, settings + bindings).expect("adds bindings");
    write_file(temp.path(), "dialogue/main.recite", valid_source());
    let schema = |speaker: &str| {
        format!(r#"{{"schema_version":1,"speakers":{{"hazel":{{}},"{speaker}":{{}}}}}}"#)
    };
    write_file(temp.path(), "schema.json", &schema("rowan"));

    let mut state = WatchState::new(temp.path().to_owned());
    let written = temp.path().join("dialogue/Calls.cs");
    for (speaker, constant) in [("rowan", "Rowan"), ("alder", "Alder")] {
        write_file(temp.path(), "schema.json", &schema(speaker));
        let mut stderr = Vec::new();
        build_once(&mut state, &mut stderr).expect("builds");
        let text = fs::read_to_string(&written).expect("reads the bindings");
        assert!(text.contains(&format!("string {constant} = ")), "{text}");
    }
    let watched = state.project_root.join("dialogue");
    assert!(!state.is_relevant_path(&watched.join("Calls.cs")));
    assert!(state.is_relevant_path(&watched.join("main.recite")));
}

#[test]
fn missing_schema_path_is_tracked_for_later_recovery() {
    let temp = TempDir::new().expect("tempdir");
    write_project_with_schema(temp.path());
    write_file(temp.path(), "dialogue/main.recite", valid_source());

    let mut state = WatchState::new(temp.path().to_owned());
    let mut stderr = Vec::new();
    let error = build_once(&mut state, &mut stderr).expect_err("missing schema is an IO error");

    assert!(error.to_string().contains("schema.json"));
    assert!(state.is_relevant_path(&state.project_root.join("schema.json")));
}

#[test]
fn fixing_invalid_source_allows_later_rebuild_to_recover() {
    let temp = TempDir::new().expect("tempdir");
    write_project(temp.path());
    write_file(
        temp.path(),
        "dialogue/main.recite",
        ":: start default\n> \n",
    );

    let mut state = WatchState::new(temp.path().to_owned());
    let mut stderr = Vec::new();
    assert_eq!(
        build_once(&mut state, &mut stderr).expect("invalid build"),
        BuildStatus::Diagnostics {
            telemetry: BuildTelemetry::none(),
        }
    );

    write_file(temp.path(), "dialogue/main.recite", valid_source());
    let mut stderr = Vec::new();
    assert_eq!(
        build_once(&mut state, &mut stderr).expect("fixed build"),
        BuildStatus::Fresh {
            asset_count: 1,
            telemetry: BuildTelemetry::none(),
        }
    );
    assert!(temp.path().join("compiled/dialogue.recitec").is_file());
}

#[test]
fn source_collection_skips_hidden_directories_and_target() {
    let temp = TempDir::new().expect("tempdir");
    write_project(temp.path());
    let kept = write_file(temp.path(), "dialogue/main.recite", valid_source());
    write_file(temp.path(), ".hidden/hidden.recite", valid_source());
    write_file(temp.path(), "target/generated.recite", valid_source());

    let sources = recite_config::discover_project(temp.path())
        .expect("project discovery")
        .documents()
        .iter()
        .map(|document| document.path().to_owned())
        .collect::<Vec<_>>();

    assert_eq!(sources, vec![kept]);
}

#[test]
fn directory_delete_events_rebuild_configured_roots_but_not_excludes() {
    let temp = TempDir::new().expect("tempdir");
    write_file(
        temp.path(),
        "recite.project.toml",
        "format_version = 1\n\n[discovery]\nsource_roots = [\"src\"]\nexcludes = [\"scratch/**\"]\n",
    );
    write_file(temp.path(), "src/main.recite", valid_source());
    fs::create_dir_all(temp.path().join("src/removed")).expect("source directory");
    fs::create_dir_all(temp.path().join("scratch/removed")).expect("excluded directory");
    let mut state = WatchState::new(temp.path().to_owned());
    let mut stderr = Vec::new();
    build_once(&mut state, &mut stderr).expect("initial build");

    let removed = Event {
        kind: EventKind::Remove(notify::event::RemoveKind::Any),
        paths: vec![state.project_root.join("src/removed")],
        attrs: Default::default(),
    };
    let excluded = Event {
        kind: EventKind::Remove(notify::event::RemoveKind::Any),
        paths: vec![state.project_root.join("scratch/removed")],
        attrs: Default::default(),
    };
    assert!(state.is_relevant_event(&removed));
    assert!(!state.is_relevant_event(&excluded));
}

#[test]
fn relevant_events_include_manifest_sources_and_schema_but_ignore_outputs() {
    let temp = TempDir::new().expect("tempdir");
    let mut state = WatchState::new(temp.path().to_owned());
    state.schema_path = Some(temp.path().join("schema.json"));

    assert!(state.is_relevant_path(&temp.path().join("recite.project.toml")));
    assert!(state.is_relevant_path(&temp.path().join("dialogue/main.recite")));
    assert!(state.is_relevant_path(&temp.path().join("schema.json")));
    assert!(!state.is_relevant_path(&temp.path().join("compiled/dialogue.recitec")));
    assert!(!state.is_relevant_path(&temp.path().join("compiled/.dialogue.recitec.42.tmp")));
    assert!(!state.is_relevant_path(&temp.path().join(".hidden/main.recite")));
    assert!(!state.is_relevant_path(&temp.path().join("target/main.recite")));
    // The same built-in exclusions as project enumeration.
    for excluded in [
        "build",
        "dist",
        "out",
        "generated",
        "vendor",
        "node_modules",
    ] {
        let path = temp.path().join(excluded).join("main.recite");
        assert!(!state.is_relevant_path(&path), "{}", path.display());
    }

    let access = Event {
        kind: EventKind::Access(AccessKind::Close(AccessMode::Read)),
        paths: vec![temp.path().join("dialogue/main.recite")],
        attrs: Default::default(),
    };
    assert!(!state.is_relevant_event(&access));
}

#[test]
fn source_directory_events_are_relevant_when_output_parent_overlaps() {
    let temp = TempDir::new().expect("tempdir");
    write_file(
        temp.path(),
        "recite.project.toml",
        r#"format_version = 1

[[scenes]]
id = "scene.start"
asset = "dialogue/out.recitec"
block = "start"
participants = ["hazel"]
"#,
    );
    write_file(temp.path(), "dialogue/main.recite", valid_source());

    let mut state = WatchState::new(temp.path().to_owned());
    let mut stderr = Vec::new();
    build_once(&mut state, &mut stderr).expect("initial build");
    let source_directory = state.project_root.join("dialogue");

    let removed = Event {
        kind: EventKind::Remove(notify::event::RemoveKind::Any),
        paths: vec![source_directory.clone()],
        attrs: Default::default(),
    };
    let renamed = Event {
        kind: EventKind::Modify(notify::event::ModifyKind::Name(
            notify::event::RenameMode::Both,
        )),
        paths: vec![source_directory],
        attrs: Default::default(),
    };
    assert!(state.is_relevant_event(&removed));
    assert!(state.is_relevant_event(&renamed));
}

#[test]
fn synthetic_relevant_events_are_debounced_into_one_rebuild() {
    let temp = TempDir::new().expect("tempdir");
    let state = WatchState::new(temp.path().to_owned());
    let batches = debounced_rebuild_count(
        &state,
        &[
            (0, "dialogue/main.recite"),
            (20, "dialogue/main.recite"),
            (40, "compiled/dialogue.recitec"),
            (260, "recite.project.toml"),
            (600, "dialogue/other.recite"),
        ],
        Duration::from_millis(250),
    );

    assert_eq!(batches, 2);
}

fn debounced_rebuild_count(
    state: &WatchState,
    events: &[(u64, &str)],
    debounce: Duration,
) -> usize {
    let mut batches = 0;
    let mut active_until = None;
    for (millis, path) in events {
        if !state.is_relevant_path(&PathBuf::from(path)) {
            continue;
        }
        let now = Duration::from_millis(*millis);
        match active_until {
            Some(until) if now <= until => {
                active_until = Some(now + debounce);
            }
            _ => {
                batches += 1;
                active_until = Some(now + debounce);
            }
        }
    }
    batches
}

#[test]
fn status_lines_mark_a_recovered_build_as_fixed() {
    let messages = Messages::load(&UiLocale::default()).expect("messages");
    let mut status = super::StatusLine::new(crate::ink::Ink::default());
    let mut output = Vec::new();
    let telemetry = || BuildTelemetry::from_duration(Duration::from_millis(12));
    for result in [
        BuildStatus::Fresh {
            asset_count: 1,
            telemetry: telemetry(),
        },
        BuildStatus::Diagnostics {
            telemetry: telemetry(),
        },
        BuildStatus::Fresh {
            asset_count: 2,
            telemetry: telemetry(),
        },
    ] {
        status
            .report(&mut output, Ok(result), &messages)
            .expect("report");
    }
    let text = String::from_utf8(output).expect("utf-8");
    let lines: Vec<&str> = text.lines().map(|line| &line[8..]).collect();
    assert_eq!(
        lines,
        [
            "  ok     built 1 asset · 12 ms",
            "  error  build failed; the last good asset is kept · 12 ms",
            "  fixed  built 2 assets · 12 ms",
        ]
    );
}
