//! `:` and `>` open completion only where they start a block target.

use std::time::Duration;

use lsp_types::request::Completion;
use lsp_types::{
    CompletionContext, CompletionParams, CompletionResponse, CompletionTriggerKind,
    PartialResultParams, Position, TextDocumentIdentifier, TextDocumentPositionParams, Uri,
    WorkDoneProgressParams,
};
use tempfile::TempDir;

use super::support::{Harness, file_uri, harness_for_root, write_file};

const INN: &str = concat!(
    ":: start default\n",
    "> @greet\n",
    "  Mind the step: it's steep.\n",
    "-> \n",
    "-> other.recite::\n",
    ":: cellar\n",
    "-> END\n",
);

fn typed(
    harness: &mut Harness,
    uri: &Uri,
    line: u32,
    character: u32,
    trigger: &str,
) -> Vec<String> {
    let response = harness.request::<Completion>(CompletionParams {
        text_document_position: TextDocumentPositionParams {
            text_document: TextDocumentIdentifier { uri: uri.clone() },
            position: Position::new(line, character),
        },
        work_done_progress_params: WorkDoneProgressParams::default(),
        partial_result_params: PartialResultParams::default(),
        context: Some(CompletionContext {
            trigger_kind: CompletionTriggerKind::TRIGGER_CHARACTER,
            trigger_character: Some(trigger.to_owned()),
        }),
    });
    let items = match response {
        Some(CompletionResponse::Array(items)) => items,
        Some(CompletionResponse::List(list)) => list.items,
        None => return Vec::new(),
    };
    items.into_iter().map(|item| item.label).collect()
}

pub(super) fn colons_and_arrows_complete_targets_but_not_punctuation() {
    let temp = TempDir::new().unwrap_or_else(|error| panic!("tempdir: {error}"));
    write_file(temp.path(), "recite.project.toml", "format_version = 1\n");
    write_file(temp.path(), "inn.recite", INN);
    write_file(temp.path(), "other.recite", ":: hall\n-> END\n");
    let mut harness = harness_for_root(temp.path());
    let inn = file_uri(&temp.path().join("inn.recite"));
    harness.did_open(inn.clone(), 1, INN);
    while harness
        .recv_publish_diagnostics_within(Duration::from_secs(120))
        .uri
        != inn
    {}

    // A colon in prose and the `>` that starts a line are punctuation.
    assert_eq!(typed(&mut harness, &inn, 2, 16, ":"), Vec::<String>::new());
    assert_eq!(typed(&mut harness, &inn, 1, 1, ">"), Vec::<String>::new());
    // `->` and `file.recite::` start block targets.
    let arrow = typed(&mut harness, &inn, 3, 2, ">");
    assert!(arrow.contains(&"cellar".to_owned()), "{arrow:?}");
    assert_eq!(typed(&mut harness, &inn, 4, 17, ":"), ["hall"]);
    harness.finish();
}
