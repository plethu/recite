#![cfg(unix)]

use crate::support::stdio;

use serde_json::json;
#[cfg(unix)]
use std::os::unix::fs as unix_fs;
use stdio::{StdioHarness, file_uri};
use tempfile::Builder;

#[test]
fn symlink_schema_keeps_configured_uri_across_startup_overlay_and_close() {
    use unix_fs::symlink;

    let temp = Builder::new()
        .prefix("recite symlink schema stdio ")
        .tempdir()
        .unwrap_or_else(|error| panic!("temporary schema directory: {error}"));
    let manifest = temp.path().join("recite.project.toml");
    let target = temp.path().join("target.json");
    let configured = temp.path().join("schema.json");
    std::fs::write(&target, "{\"schema_version\":\"bad\"}\n")
        .unwrap_or_else(|error| panic!("write target schema: {error}"));
    symlink(&target, &configured).unwrap_or_else(|error| panic!("symlink schema: {error}"));
    std::fs::write(
        &manifest,
        "format_version = 1\n[project]\nschema = \"schema.json\"\n",
    )
    .unwrap_or_else(|error| panic!("write schema manifest: {error}"));

    let configured_uri = file_uri(&configured);
    let target_uri = file_uri(&target);
    assert_ne!(configured_uri, target_uri);
    let mut harness = StdioHarness::start(&json!({
        "capabilities": {},
        "rootUri": file_uri(temp.path())
    }));
    let startup = harness.barrier(&configured_uri);
    assert_eq!(startup.len(), 1, "startup schema messages: {startup:?}");
    assert_schema_message(&startup[0], &configured_uri, None, false);

    harness.notify(
        "textDocument/didOpen",
        &json!({
            "textDocument": {
                "uri": target_uri.clone(),
                "languageId": "json",
                "version": 4,
                "text": "{\"schema_version\":1}\n"
            }
        }),
    );
    let opened = harness.barrier(&target_uri);
    assert_eq!(opened.len(), 2, "overlay schema messages: {opened:?}");
    assert_schema_message(&opened[0], &configured_uri, None, true);
    assert_schema_message(&opened[1], &target_uri, Some(4), true);

    harness.notify(
        "textDocument/didClose",
        &json!({ "textDocument": { "uri": target_uri.clone() } }),
    );
    let closed = harness.barrier(&target_uri);
    assert_eq!(closed.len(), 2, "closed schema messages: {closed:?}");
    assert_schema_message(&closed[0], &target_uri, None, true);
    assert_schema_message(&closed[1], &configured_uri, None, false);
    harness.finish();
}

#[test]
fn closing_retired_schema_alias_clears_exact_uri_when_target_is_saved_dialogue() {
    use unix_fs::symlink;

    let temp = tempfile::tempdir().unwrap();
    let manifest = temp.path().join("recite.project.toml");
    let target = temp.path().join("target.recite");
    let configured = temp.path().join("schema.json");
    std::fs::write(&target, "{\"schema_version\":1}\n").unwrap();
    symlink(&target, &configured).unwrap();
    std::fs::write(
        &manifest,
        "format_version = 1\n[project]\nschema = \"schema.json\"\n",
    )
    .unwrap();
    let configured_uri = file_uri(&configured);
    let mut harness = StdioHarness::start(&json!({
        "capabilities": {}, "rootUri": file_uri(temp.path())
    }));
    let found = harness.barrier(&configured_uri);
    assert!(found.is_empty(), "{found:?}");
    harness.notify(
        "textDocument/didOpen",
        &json!({ "textDocument": {
        "uri": configured_uri, "languageId": "json", "version": 7,
        "text": "{\"schema_version\":\"overlay\"}\n"
    } }),
    );
    let opened = harness.barrier(&configured_uri);
    assert_eq!(opened.len(), 1, "open schema messages: {opened:?}");
    assert_schema_message(&opened[0], &configured_uri, Some(7), false);
    std::fs::write(&manifest, "format_version = 1\n").unwrap();
    harness.notify(
        "workspace/didChangeWatchedFiles",
        &json!({ "changes": [
        { "uri": file_uri(&manifest), "type": 2 }
    ] }),
    );
    let retired = harness.barrier(&configured_uri);
    assert_eq!(retired.len(), 1, "retired schema messages: {retired:?}");
    assert_schema_message(&retired[0], &configured_uri, Some(7), true);

    harness.notify(
        "textDocument/didClose",
        &json!({ "textDocument": { "uri": configured_uri } }),
    );

    let closed = harness.barrier(&configured_uri);
    assert_eq!(closed.len(), 1, "closed schema alias messages: {closed:?}");
    assert_schema_message(&closed[0], &configured_uri, None, true);
    harness.finish();
}

fn assert_schema_message(
    message: &serde_json::Value,
    uri: &str,
    version: Option<i64>,
    empty: bool,
) {
    assert_eq!(message["method"], "textDocument/publishDiagnostics");
    assert_eq!(message["params"]["uri"], uri);
    assert_eq!(message["params"]["version"].as_i64(), version);
    assert_eq!(
        message["params"]["diagnostics"]
            .as_array()
            .is_some_and(Vec::is_empty),
        empty,
        "schema diagnostics payload: {message}"
    );
}
