use lsp_types::{Position, Range, TextDocumentContentChangeEvent};

use super::support::{Harness, full_change, uri};

pub(super) fn full_change_replaces_and_clears_diagnostics() {
    let harness = Harness::start();
    let uri = uri("file:///workspace/dialogue/change.recite");

    harness.did_open(uri.clone(), 1, "oops\n:: tavern\n");
    assert!(
        !harness.recv_publish_diagnostics().diagnostics.is_empty(),
        "expected some diagnostics"
    );

    harness.did_change(
        uri,
        2,
        vec![full_change(":: tavern default\n> @hg50s57\n  Hello.\n")],
    );
    let published = harness.recv_publish_diagnostics();
    assert_eq!(published.version, Some(2));
    assert_eq!(published.diagnostics, []);

    harness.finish();
}

pub(super) fn stale_versions_do_not_publish_or_overwrite_newer_text() {
    let harness = Harness::start();
    let uri = uri("file:///workspace/dialogue/stale.recite");

    harness.did_open(uri.clone(), 3, ":: tavern default\n> @jkykmx3\n  Hello.\n");
    assert_eq!(harness.recv_publish_diagnostics().diagnostics, []);

    harness.did_change(uri, 2, vec![full_change("oops\n:: tavern\n")]);
    harness.assert_no_message();

    harness.finish();
}

pub(super) fn malformed_changes_are_ignored() {
    let harness = Harness::start();
    let uri = uri("file:///workspace/dialogue/non-full.recite");

    harness.did_open(uri.clone(), 1, ":: tavern default\n> @q6czkhj\n  Hello.\n");
    assert_eq!(harness.recv_publish_diagnostics().diagnostics, []);

    harness.did_change(
        uri.clone(),
        2,
        vec![TextDocumentContentChangeEvent {
            range: Some(Range {
                start: Position {
                    line: 0,
                    character: 0,
                },
                end: Position {
                    line: 0,
                    character: 0,
                },
            }),
            range_length: Some(1),
            text: "oops".to_owned(),
        }],
    );
    harness.did_change(uri.clone(), 3, vec![]);
    harness.did_change(
        uri,
        4,
        vec![full_change(":: tavern default\n> @dzhemxw\n  Hello.\n")],
    );
    let published = harness.recv_publish_diagnostics();
    assert_eq!(published.version, Some(4));
    assert_eq!(published.diagnostics, []);

    harness.finish();
}

pub(super) fn change_for_unopened_document_is_ignored() {
    let harness = Harness::start();
    let uri = uri("file:///workspace/dialogue/unopened.recite");

    harness.did_change(uri, 1, vec![full_change("oops\n:: tavern\n")]);
    harness.assert_no_message();

    harness.finish();
}
