use std::cell::Cell;

use lsp_types::{
    CodeActionContext, CodeActionKind, CodeActionParams, PartialResultParams, Position, Range,
    TextDocumentIdentifier, Uri, WorkDoneProgressParams,
};
use recite_compiler::authoring::{
    AuthoringKernel, AuthoringRequest, CancellationToken, SavedDocument, SnapshotGeneration,
};
use recite_core::{DocumentKey, Indent};
use recite_ui::UiCatalog;

use super::{CodeActionDocument, code_action};
use crate::edit_projection::EditDocument;
use crate::position::PositionEncoding;
use crate::summary::{FileIdentity, FileSummary, OpenFileIdentity, OpenFileScope};

/// How many times a quick-fix request on the second line of `source` asks for the project indent.
fn indent_lookups(source: &str) -> usize {
    let key = DocumentKey::new("main.recite").unwrap_or_else(|error| panic!("key: {error}"));
    let uri: Uri = "file:///project/main.recite"
        .parse()
        .unwrap_or_else(|error| panic!("uri: {error}"));
    let mut kernel = AuthoringKernel::new();
    kernel
        .apply(AuthoringRequest::new(
            SnapshotGeneration::initial(),
            [SavedDocument::new(key.clone(), source)],
            [],
        ))
        .unwrap_or_else(|error| panic!("source accepted: {error:?}"));
    let snapshot = kernel.snapshot();
    let document = snapshot
        .document(&key)
        .unwrap_or_else(|| panic!("document is in the snapshot"));
    let identity = FileIdentity::Open(OpenFileIdentity {
        uri: uri.clone(),
        saved_path: None,
        project_relative_path: None,
        partition: "standalone".to_owned(),
        scope: OpenFileScope::Standalone,
    });
    let summary = FileSummary::from_authoring(identity, None, document);
    let documents = [CodeActionDocument {
        source: EditDocument {
            key: document.key(),
            uri: &uri,
            text: document.source_text(),
            layer: document.layer(),
            version: document.version(),
            encoding: PositionEncoding::Utf16,
        },
        summary: &summary,
    }];
    let params = CodeActionParams {
        text_document: TextDocumentIdentifier { uri: uri.clone() },
        range: Range::new(Position::new(1, 2), Position::new(1, 2)),
        context: CodeActionContext {
            diagnostics: Vec::new(),
            only: Some(vec![CodeActionKind::QUICKFIX]),
            trigger_kind: None,
        },
        work_done_progress_params: WorkDoneProgressParams::default(),
        partial_result_params: PartialResultParams::default(),
    };
    let lookups = Cell::new(0);
    let control = CancellationToken::new();
    let _ = code_action(
        &params,
        &snapshot.query(&control),
        &documents,
        None,
        None,
        &|| {
            lookups.set(lookups.get() + 1);
            Some(Indent::default())
        },
        &UiCatalog::load_default().unwrap_or_else(|error| panic!("catalogue: {error}")),
    );
    lookups.get()
}

#[test]
fn the_project_indent_is_looked_up_only_when_a_header_prose_fix_needs_it() {
    assert_eq!(
        indent_lookups(":: start default\n> @a1\n  Evening.\n-> END\n"),
        0
    );
    assert_eq!(
        indent_lookups(":: start default\n> Evening falls. @a1\n-> END\n"),
        1
    );
}
