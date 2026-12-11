//! Folding, document symbols and workspace symbols through the server.

use std::time::Duration;

use lsp_types::request::{DocumentSymbolRequest, FoldingRangeRequest, WorkspaceSymbolRequest};
use lsp_types::{
    DocumentSymbolParams, DocumentSymbolResponse, FoldingRangeParams, OneOf, PartialResultParams,
    TextDocumentIdentifier, WorkDoneProgressParams, WorkspaceSymbolParams, WorkspaceSymbolResponse,
};
use tempfile::TempDir;

use super::support::{file_uri, harness_for_root, write_file};

const INN: &str = ":: arrival default\n> @greeting\n  Evening.\n  ? @stay\n    Stay.\n    -> cellar.recite::cellar_door\n";
const CELLAR: &str = ":: cellar_door\n> @creak\n  The door creaks.\n-> END\n";

pub(super) fn an_open_document_folds_and_outlines_and_symbols_span_the_project() {
    let temp = TempDir::new().unwrap_or_else(|error| panic!("tempdir: {error}"));
    write_file(temp.path(), "recite.project.toml", "format_version = 1\n");
    write_file(temp.path(), "dialogue/inn.recite", INN);
    write_file(temp.path(), "dialogue/cellar.recite", CELLAR);
    let mut harness = harness_for_root(temp.path());
    let inn = file_uri(&temp.path().join("dialogue/inn.recite"));
    harness.did_open(inn.clone(), 1, INN);
    while harness
        .recv_publish_diagnostics_within(Duration::from_secs(120))
        .uri
        != inn
    {}
    let document = TextDocumentIdentifier { uri: inn };

    let folds = harness
        .request::<FoldingRangeRequest>(FoldingRangeParams {
            text_document: document.clone(),
            work_done_progress_params: WorkDoneProgressParams::default(),
            partial_result_params: PartialResultParams::default(),
        })
        .unwrap_or_default();
    let folds = folds
        .iter()
        .map(|range| (range.start_line, range.end_line))
        .collect::<Vec<_>>();
    // The block, the greeting holding its choice, and the choice with its divert.
    assert_eq!(folds, [(0, 5), (1, 5), (3, 5)]);

    let Some(DocumentSymbolResponse::Nested(symbols)) =
        harness.request::<DocumentSymbolRequest>(DocumentSymbolParams {
            text_document: document,
            work_done_progress_params: WorkDoneProgressParams::default(),
            partial_result_params: PartialResultParams::default(),
        })
    else {
        panic!("expected a symbol tree");
    };
    assert_eq!(symbols[0].name, "arrival");
    assert_eq!(symbols[0].children.as_ref().map(Vec::len), Some(1));

    let found = harness.request::<WorkspaceSymbolRequest>(WorkspaceSymbolParams {
        query: "cdr".to_owned(),
        work_done_progress_params: WorkDoneProgressParams::default(),
        partial_result_params: PartialResultParams::default(),
    });
    // A symbol with a full location has the same JSON shape as the older flat form, which the
    // untagged response type tries first.
    let names = match found {
        Some(WorkspaceSymbolResponse::Flat(found)) => found
            .iter()
            .map(|symbol| (symbol.name.clone(), symbol.location.clone()))
            .collect::<Vec<_>>(),
        Some(WorkspaceSymbolResponse::Nested(found)) => found
            .iter()
            .filter_map(|symbol| match &symbol.location {
                OneOf::Left(location) => Some((symbol.name.clone(), location.clone())),
                OneOf::Right(_) => None,
            })
            .collect(),
        None => panic!("expected workspace symbols"),
    };
    let names = names
        .iter()
        .map(|(name, location)| {
            (
                name.as_str(),
                location.uri.as_str().ends_with("cellar.recite"),
                location.range.start.line,
            )
        })
        .collect::<Vec<_>>();
    // `cdr` matches `cellar_door` in order, from the unopened file, and no stable ID.
    assert_eq!(names, [("cellar_door", true, 0)]);
    harness.finish();
}
