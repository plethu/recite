//! Document formatting through the server.

use lsp_types::request::Formatting;
use lsp_types::{
    CodeActionContext, CodeActionKind, CodeActionParams, DocumentFormattingParams,
    FormattingOptions, PartialResultParams, Position, Range, TextDocumentIdentifier, TextEdit,
    WorkDoneProgressParams,
};
use tempfile::TempDir;

use super::support::{Harness, file_uri, harness_for_root, uri, write_file};

// The last line has no newline and a comment outside the Basic Multilingual Plane, so its edit
// ends at the line's length in the negotiated encoding rather than at the start of a next line.
const MESSY: &str = ":: start default\n>  @greeting\n    Évening.  \n\n\n->END\n#  café 🌙  ";
const CANONICAL: &str = ":: start default\n> @greeting\n  Évening.  \n\n-> END\n#  café 🌙\n";

fn format(harness: &mut Harness, document: &lsp_types::Uri) -> Vec<TextEdit> {
    harness
        .request::<Formatting>(DocumentFormattingParams {
            text_document: TextDocumentIdentifier {
                uri: document.clone(),
            },
            options: FormattingOptions::default(),
            work_done_progress_params: WorkDoneProgressParams::default(),
        })
        .unwrap_or_default()
}

/// `text` with whole-line `edits` applied, checking that each one covers exactly its line, with
/// `width` measuring a line in the negotiated encoding.
fn apply(text: &str, edits: &[TextEdit], width: fn(&str) -> usize) -> String {
    let mut lines: Vec<String> = text.split_inclusive('\n').map(ToOwned::to_owned).collect();
    for edit in edits.iter().rev() {
        let index = usize::try_from(edit.range.start.line).expect("line");
        let line = &lines[index];
        let end = if line.ends_with('\n') {
            Position::new(edit.range.start.line + 1, 0)
        } else {
            let units = u32::try_from(width(line)).expect("width");
            Position::new(edit.range.start.line, units)
        };
        assert_eq!(edit.range.start.character, 0);
        assert_eq!(edit.range.end, end, "{edit:?} doesn't cover its line");
        lines[index].clone_from(&edit.new_text);
    }
    lines.concat()
}

pub(super) fn formatting_rewrites_changed_lines_into_the_canonical_layout() {
    let utf16: fn(&str) -> usize = |line| line.encode_utf16().count();
    let encodings = [(&["utf-16"][..], utf16), (&["utf-8"][..], str::len)];
    for ((offered, width), newline) in encodings
        .into_iter()
        .flat_map(|encoding| ["\n", "\r\n"].map(|newline| (encoding, newline)))
    {
        let messy = MESSY.replace('\n', newline);
        let mut harness = Harness::start_offering(offered);
        let document = uri("file:///workspace/dialogue/format.recite");
        harness.did_open(document.clone(), 1, &messy);
        let _ = harness.recv_publish_diagnostics();

        let edits = format(&mut harness, &document);
        let lines: Vec<u32> = edits.iter().map(|edit| edit.range.start.line).collect();
        assert_eq!(lines, [1, 2, 4, 5, 6], "only changed lines are edited");
        assert_eq!(
            apply(&messy, &edits, width),
            CANONICAL.replace('\n', newline)
        );

        harness.finish();
    }
}

pub(super) fn formatting_leaves_a_document_with_errors_alone() {
    let mut harness = Harness::start();
    let document = uri("file:///workspace/dialogue/broken.recite");
    harness.did_open(
        document.clone(),
        1,
        ":: start default\n> @greeting\n    Hello.\n  -> END\n",
    );
    let _ = harness.recv_publish_diagnostics();

    assert_eq!(format(&mut harness, &document), []);

    harness.finish();
}

/// Opens `text` and waits for its own diagnostics, past any published for the rest of the project.
/// Opens `document` and returns the diagnostics first published for it.
fn open(harness: &Harness, document: &lsp_types::Uri, text: &str) -> Vec<lsp_types::Diagnostic> {
    harness.did_open(document.clone(), 1, text);
    loop {
        let published = harness.recv_publish_diagnostics();
        if &published.uri == document {
            return published.diagnostics;
        }
    }
}

/// The quick fixes offered on the second line of `document`, serialised.
fn quick_fixes_on_second_line(harness: &mut Harness, document: lsp_types::Uri) -> String {
    let actions = harness
        .code_action(CodeActionParams {
            text_document: TextDocumentIdentifier { uri: document },
            range: Range::new(Position::new(1, 2), Position::new(1, 2)),
            context: CodeActionContext {
                diagnostics: Vec::new(),
                only: Some(vec![CodeActionKind::QUICKFIX]),
                trigger_kind: None,
            },
            work_done_progress_params: WorkDoneProgressParams::default(),
            partial_result_params: PartialResultParams::default(),
        })
        .unwrap_or_default();
    serde_json::to_string(&actions).expect("serialisable actions")
}

const ON_HEADER: &str = ":: lamps\n> The lamps are lit. @lamps\n-> END\n";

pub(super) fn formatting_and_quick_fixes_follow_the_project_indent() {
    let temp = TempDir::new().unwrap_or_else(|error| panic!("tempdir: {error}"));
    let messy = ":: start default\n> @greeting\n    Evening.\n-> END\n";
    write_file(
        temp.path(),
        "recite.project.toml",
        "format_version = 1\n\n[discovery]\nsource_roots = [\"dialogue\"]\n\n[format]\nindent = \"tab\"\n",
    );
    // Outside the source roots, as `recite fmt scratch/` would still format it.
    write_file(temp.path(), "scratch/messy.recite", messy);
    write_file(temp.path(), "dialogue/header.recite", ON_HEADER);
    // One server for each document, since opening a second republishes the first's diagnostics.
    let mut harness = harness_for_root(temp.path());
    let document = file_uri(&temp.path().join("scratch/messy.recite"));
    open(&harness, &document, messy);
    let edits = format(&mut harness, &document);
    let utf16: fn(&str) -> usize = |line| line.encode_utf16().count();
    assert_eq!(
        apply(messy, &edits, utf16),
        ":: start default\n> @greeting\n\tEvening.\n-> END\n"
    );
    harness.finish();

    let mut harness = harness_for_root(temp.path());
    let document = file_uri(&temp.path().join("dialogue/header.recite"));
    open(&harness, &document, ON_HEADER);
    let moved = quick_fixes_on_second_line(&mut harness, document);
    assert!(moved.contains(r"> @lamps\n\tThe lamps are lit."), "{moved}");

    harness.finish();
}

pub(super) fn formatting_refuses_when_the_project_manifest_cannot_be_read() {
    let temp = TempDir::new().unwrap_or_else(|error| panic!("tempdir: {error}"));
    let messy = ":: start default\n> @greeting\n    Evening.\n-> END\n";
    write_file(
        temp.path(),
        "recite.project.toml",
        "format_version = 1\n\n[format]\nindent = 3\n",
    );
    write_file(temp.path(), "dialogue/messy.recite", messy);
    let mut harness = harness_for_root(temp.path());
    let document = file_uri(&temp.path().join("dialogue/messy.recite"));
    open(&harness, &document, messy);

    let response = harness.raw_request_response(
        <Formatting as lsp_types::request::Request>::METHOD,
        serde_json::json!({
            "textDocument": { "uri": document.as_str() },
            "options": { "tabSize": 4, "insertSpaces": true },
        }),
    );
    let error = response.response_result.expect_err("formatting is refused");
    assert_eq!(error.code, lsp_server::ErrorCode::RequestFailed as i32);
    assert!(
        error.message.contains("recite.project.toml"),
        "{}",
        error.message
    );
    assert!(
        error.message.contains(r#"2, 4 or "tab""#),
        "{}",
        error.message
    );
    harness.finish();

    // Without a readable indent the header-prose fix isn't offered, though its diagnostic is.
    write_file(temp.path(), "dialogue/header.recite", ON_HEADER);
    let mut harness = harness_for_root(temp.path());
    let document = file_uri(&temp.path().join("dialogue/header.recite"));
    let diagnostics = open(&harness, &document, ON_HEADER);
    assert!(
        diagnostics.iter().any(|diagnostic| diagnostic.code
            == Some(lsp_types::NumberOrString::String("RECITE_PARSE019".into()))),
        "{diagnostics:?}"
    );
    let offered = quick_fixes_on_second_line(&mut harness, document);
    assert!(!offered.contains("The lamps are lit."), "{offered}");
    harness.finish();
}
