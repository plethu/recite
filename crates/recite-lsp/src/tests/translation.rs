use std::fmt::Write as _;
use std::path::Path;
use std::time::Duration;

use lsp_types::notification::{DidChangeWatchedFiles, Notification as _};
use lsp_types::{
    Diagnostic, DiagnosticSeverity, DidChangeWatchedFilesParams, FileChangeType, FileEvent,
    NumberOrString, Uri,
};
use tempfile::TempDir;

use super::support::{Harness, file_uri, full_change, harness_for_root, write_file};

const ONE_LINE: &str = ":: gate default\n> @pass\n  You may pass.\n-> END\n";
const TWO_LINES: &str =
    ":: gate default\n> @pass\n  You may pass.\n> @toll\n  Pay first.\n-> END\n";

fn french(entries: &[(&str, &str, &str)]) -> String {
    let mut catalog = "msgid \"\"\nmsgstr \"\"\n\"Language: fr\\n\"\n".to_owned();
    for (context, text, translation) in entries {
        let _ = write!(
            catalog,
            "\nmsgctxt \"{context}\"\nmsgid \"{text}\"\nmsgstr \"{translation}\"\n"
        );
    }
    catalog
}

fn project(root: &Path) {
    write_file(
        root,
        "recite.project.toml",
        "format_version = 1\n\n[discovery]\ncatalogs = [\"locale/*.po\"]\n",
    );
    write_file(root, "gate.recite", ONE_LINE);
    write_file(
        root,
        "locale/fr.po",
        &french(&[("pass", "You may pass.", "Passez.")]),
    );
}

/// The translation findings of the next publication for `uri`.
fn next_findings(harness: &Harness, uri: &Uri) -> Vec<Diagnostic> {
    loop {
        let published = harness.recv_publish_diagnostics_within(Duration::from_secs(120));
        if &published.uri == uri {
            return published
                .diagnostics
                .into_iter()
                .filter(|diagnostic| {
                    diagnostic.code
                        == Some(NumberOrString::String("RECITE_TRANSLATION001".to_owned()))
                })
                .collect();
        }
    }
}

pub(super) fn a_new_line_needs_translating_until_its_catalogue_has_it() {
    let temp = TempDir::new().unwrap_or_else(|error| panic!("tempdir: {error}"));
    let root = temp.path();
    project(root);
    let harness = harness_for_root(root);
    let uri = file_uri(&root.join("gate.recite"));

    harness.did_open(uri.clone(), 1, ONE_LINE);
    assert_eq!(next_findings(&harness, &uri), []);

    // Typed, not saved.
    harness.did_change(uri.clone(), 2, vec![full_change(TWO_LINES)]);
    let findings = next_findings(&harness, &uri);
    let [finding] = &findings[..] else {
        panic!("one finding on the block: {findings:?}");
    };
    assert_eq!(finding.severity, Some(DiagnosticSeverity::INFORMATION));
    assert_eq!(finding.range.start.line, 0);
    assert_eq!(
        finding.message,
        "1 line or choice in block `gate` needs translating: fr"
    );
    let related = finding.related_information.as_deref().unwrap_or_default();
    assert_eq!(related.len(), 1);
    assert_eq!(related[0].location.range.start.line, 4);

    write_file(
        root,
        "locale/fr.po",
        &french(&[
            ("pass", "You may pass.", "Passez."),
            ("toll", "Pay first.", "Payez d'abord."),
        ]),
    );
    harness.send_notification(
        DidChangeWatchedFiles::METHOD,
        DidChangeWatchedFilesParams {
            changes: vec![FileEvent::new(
                file_uri(&root.join("locale/fr.po")),
                FileChangeType::CHANGED,
            )],
        },
    );
    assert_eq!(next_findings(&harness, &uri), []);
    harness.finish_after_publications();
}
