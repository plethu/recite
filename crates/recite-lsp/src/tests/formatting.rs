//! Document formatting through the server.

use lsp_types::request::Formatting;
use lsp_types::{
    DocumentFormattingParams, FormattingOptions, Position, TextDocumentIdentifier, TextEdit,
    WorkDoneProgressParams,
};

use super::support::{Harness, uri};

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
