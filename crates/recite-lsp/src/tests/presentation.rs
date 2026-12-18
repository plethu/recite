//! Semantic tokens and inlay hints through the server.

use std::time::Duration;

use lsp_server::Message;
use lsp_types::request::{
    InlayHintRefreshRequest, InlayHintRequest, Request as _, SemanticTokensFullRequest,
    SemanticTokensRefresh,
};
use lsp_types::{
    InlayHintLabel, InlayHintParams, PartialResultParams, Position, Range, SemanticTokensParams,
    SemanticTokensResult, TextDocumentIdentifier, TextEdit, WorkDoneProgressParams,
};
use serde_json::json;
use tempfile::TempDir;

use super::support::{Harness, file_uri, harness_for_root, write_file};

const SCHEMA: &str = r#"schema_version = 1

[producer]
id = "dialogue"

[speakers.handler]
display_name = "Handler"

[speakers.maya]
display_name = "Maya"

[effects.alarm]
modes = ["immediate"]
"#;

const SCENE: &str = concat!(
    ":: comms default speaker=handler\n",
    "> @plan\n",
    "  Guard changes at midnight.\n",
    "> speaker=maya @note\n",
    "  Three minutes.\n",
    "> mood=dry @reply\n",
    "  Then we move.\n",
    "! immediate alarm()\n",
    "-> comms\n",
);

pub(super) fn semantic_tokens_and_inlay_hints_come_from_the_schema_and_the_project() {
    let temp = TempDir::new().unwrap_or_else(|error| panic!("tempdir: {error}"));
    write_file(
        temp.path(),
        "recite.project.toml",
        "format_version = 1\n[project]\nschema = \"schema.toml\"\n",
    );
    write_file(temp.path(), "schema.toml", SCHEMA);
    write_file(temp.path(), "dialogue/scene.recite", SCENE);
    let mut harness = harness_for_root(temp.path());
    let scene = file_uri(&temp.path().join("dialogue/scene.recite"));
    harness.did_open(scene.clone(), 1, SCENE);
    // Without refresh support the client is never asked to refresh, so the replies below come
    // straight after the diagnostics.
    while harness
        .recv_publish_diagnostics_within(Duration::from_secs(120))
        .uri
        != scene
    {}
    let document = TextDocumentIdentifier { uri: scene };

    let Some(SemanticTokensResult::Tokens(tokens)) =
        harness.request::<SemanticTokensFullRequest>(SemanticTokensParams {
            text_document: document.clone(),
            work_done_progress_params: WorkDoneProgressParams::default(),
            partial_result_params: PartialResultParams::default(),
        })
    else {
        panic!("expected semantic tokens");
    };
    let encoded: Vec<[u32; 4]> = tokens
        .data
        .iter()
        .map(|token| {
            [
                token.delta_line,
                token.delta_start,
                token.length,
                token.token_type,
            ]
        })
        .collect();
    // handler (class), @plan (macro), maya (class), @note and @reply (macro), alarm (function).
    assert_eq!(
        encoded,
        [
            [0, 25, 7, 0],
            [1, 2, 5, 3],
            [2, 10, 4, 0],
            [0, 5, 5, 3],
            [2, 11, 6, 3],
            [2, 12, 5, 1],
        ]
    );

    let hints = harness
        .request::<InlayHintRequest>(InlayHintParams {
            text_document: document,
            range: Range::new(Position::new(0, 0), Position::new(8, 0)),
            work_done_progress_params: WorkDoneProgressParams::default(),
        })
        .unwrap_or_default();
    let hints: Vec<(Position, String, Option<Vec<TextEdit>>)> = hints
        .into_iter()
        .map(|hint| {
            let InlayHintLabel::String(label) = hint.label else {
                panic!("hints are plain labels");
            };
            (hint.position, label, hint.text_edits)
        })
        .collect();
    let inherited = |line, character| {
        let at = Position::new(line, character);
        (
            at,
            "speaker=handler".to_owned(),
            Some(vec![TextEdit::new(
                Range::new(at, at),
                " speaker=handler".to_owned(),
            )]),
        )
    };
    assert_eq!(
        hints,
        [
            (Position::new(0, 32), "← 1 incoming link".to_owned(), None),
            inherited(1, 1),
            inherited(5, 1),
        ]
    );
}

pub(super) fn clients_that_can_refresh_are_asked_to_after_each_analysis() {
    let temp = TempDir::new().unwrap_or_else(|error| panic!("tempdir: {error}"));
    write_file(temp.path(), "recite.project.toml", "format_version = 1\n");
    write_file(temp.path(), "dialogue/scene.recite", SCENE);
    let (harness, _) = Harness::start_with_result(json!({
        "capabilities": {
            "workspace": {
                "inlayHint": { "refreshSupport": true },
                "semanticTokens": { "refreshSupport": true }
            }
        },
        "rootUri": file_uri(temp.path()).as_str()
    }));
    let scene = file_uri(&temp.path().join("dialogue/scene.recite"));
    harness.did_open(scene, 1, SCENE);
    let mut asked = Vec::new();
    while asked.len() < 2 {
        if let Message::Request(request) = harness.recv_within(Duration::from_secs(120)) {
            asked.push(request.method);
        }
    }
    asked.sort();
    assert_eq!(
        asked,
        [
            InlayHintRefreshRequest::METHOD,
            SemanticTokensRefresh::METHOD
        ]
    );
}
