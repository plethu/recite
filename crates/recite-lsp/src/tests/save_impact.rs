use std::path::Path;
use std::process::Command;
use std::time::Duration;

use lsp_types::notification::{LogMessage, Notification as _, PublishDiagnostics};
use lsp_types::{
    DiagnosticSeverity, LogMessageParams, NumberOrString, PublishDiagnosticsParams, Uri,
};
use tempfile::TempDir;

use recite_compiler::authoring::BuildControl;

use super::support::{Harness, file_uri, full_change, harness_for_root, write_file};
use recite_build::save_impact::{ImpactAnalyzer, Interrupted, Trigger};

const MANIFEST: &str = concat!(
    "format_version = 1\n\n",
    "[saves]\n",
    "baseline = \"v1\"\n\n",
    "[[scenes]]\n",
    "id = \"harbour\"\n",
    "asset = \"build/dialogue.recitec\"\n",
    "block = \"start\"\n",
    "participants = [\"narrator\"]\n",
);

const RELEASED: &str = concat!(
    ":: start default speaker=narrator\n",
    "> @arrive\n",
    "  The ferry docks.\n",
    "> @ask\n",
    "  Where to?\n",
    "  ? @town\n",
    "    Into town.\n",
    "    -> town\n",
    "  ? @stay\n",
    "    Stay aboard.\n",
    "    -> END\n",
    "\n",
    ":: town\n",
    "> @square\n",
    "  The square is quiet.\n",
    "! blocking open_map(town)\n",
    "> @fold\n",
    "  You fold the map.\n",
    "-> END\n",
);

/// The `:: town` header, zero-based.
const TOWN_HEADER: u32 = 12;

fn git(root: &Path, args: &[&str]) {
    let status = Command::new("git")
        .arg("-C")
        .arg(root)
        .args([
            "-c",
            "user.name=Recite",
            "-c",
            "user.email=recite@example.invalid",
        ])
        .args(["-c", "commit.gpgsign=false", "-c", "tag.gpgsign=false"])
        .args(args)
        .status()
        .unwrap_or_else(|error| panic!("git runs: {error}"));
    assert!(status.success(), "git {args:?}");
}

/// A project whose `v1` tag is [`RELEASED`] and whose manifest names `v1`.
fn released_project(manifest: &str) -> TempDir {
    let temp = TempDir::new().unwrap_or_else(|error| panic!("tempdir: {error}"));
    git(temp.path(), &["init", "-q", "-b", "main"]);
    write_file(temp.path(), "recite.project.toml", manifest);
    write_file(temp.path(), "main.recite", RELEASED);
    git(temp.path(), &["add", "."]);
    git(temp.path(), &["commit", "-q", "-m", "release"]);
    git(temp.path(), &["tag", "v1"]);
    temp
}

fn save_fallbacks(published: &PublishDiagnosticsParams) -> Vec<&lsp_types::Diagnostic> {
    published
        .diagnostics
        .iter()
        .filter(|diagnostic| {
            diagnostic.code == Some(NumberOrString::String("RECITE_SAVE001".to_owned()))
        })
        .collect()
}

/// Publications for `uri` until one satisfies `done`. Each save-impact run
/// compiles the project, which takes a while in unoptimised test builds.
fn publication_until(
    harness: &Harness,
    uri: &Uri,
    done: impl Fn(&PublishDiagnosticsParams) -> bool,
) -> PublishDiagnosticsParams {
    loop {
        let notification = harness.recv_notification_within(Duration::from_secs(120));
        if notification.method != PublishDiagnostics::METHOD {
            continue;
        }
        let published: PublishDiagnosticsParams = serde_json::from_value(notification.params)
            .unwrap_or_else(|error| panic!("diagnostics: {error}"));
        if &published.uri == uri && done(&published) {
            return published;
        }
    }
}

/// Writes `text` to disk and tells the server, as an editor saving would.
fn save(harness: &Harness, root: &Path, uri: &Uri, version: i32, text: &str) {
    write_file(root, "main.recite", text);
    harness.did_change(uri.clone(), version, vec![full_change(text)]);
    harness.did_save(uri.clone());
}

pub(super) fn save_fallback_appears_and_clears_as_saves_move() {
    let temp = released_project(MANIFEST);
    let root = temp.path();
    let harness = harness_for_root(root);
    let uri = file_uri(&root.join("main.recite"));
    harness.did_open(uri.clone(), 1, RELEASED);

    let changed = RELEASED.replace("open_map(town)", "open_map(harbour)");
    save(&harness, root, &uri, 2, &changed);
    let published = publication_until(&harness, &uri, |published| {
        !save_fallbacks(published).is_empty()
    });
    let [fallback] = save_fallbacks(&published)[..] else {
        panic!("one fallback group: {published:?}");
    };
    assert_eq!(fallback.severity, Some(DiagnosticSeverity::INFORMATION));
    assert_eq!(fallback.range.start.line, TOWN_HEADER);
    assert_eq!(
        fallback.message,
        "1 save point in block `town` from the baseline release falls back: a statement \
         between @square and the save point was added, removed or edited"
    );

    // Reverting lets the saves resume again.
    save(&harness, root, &uri, 3, RELEASED);
    publication_until(&harness, &uri, |published| {
        save_fallbacks(published).is_empty()
    });
    harness.finish_after_publications();
}

pub(super) fn interrupted_analysis_is_repeated_whole() {
    let temp = released_project(MANIFEST);
    let root = temp.path();
    let changed = RELEASED.replace("open_map(town)", "open_map(harbour)");
    write_file(root, "main.recite", &changed);
    let paths = [(root.join("main.recite"), Trigger::Saved)];
    let mut analyzer = ImpactAnalyzer::default();

    let stopped = BuildControl::new();
    stopped.cancel();
    assert_eq!(analyzer.run(&paths, &stopped).err(), Some(Interrupted));
    // Nothing from the interrupted run counts as published.
    let batch = analyzer
        .run(&paths, &BuildControl::new())
        .unwrap_or_else(|Interrupted| panic!("an uncancelled run completes"));
    let [project] = &batch.projects[..] else {
        panic!("one analyzed project: {batch:?}");
    };
    assert_eq!(project.sources.values().flatten().count(), 1);
}

/// [`MANIFEST`] with a second scene that starts at `town`, built to its own asset.
const TWO_SCENES: &str = concat!(
    "format_version = 1\n\n",
    "[saves]\n",
    "baseline = \"v1\"\n\n",
    "[[scenes]]\n",
    "id = \"harbour\"\n",
    "asset = \"build/harbour.recitec\"\n",
    "block = \"start\"\n",
    "participants = [\"narrator\"]\n\n",
    "[[scenes]]\n",
    "id = \"town\"\n",
    "asset = \"build/town.recitec\"\n",
    "block = \"town\"\n",
    "participants = [\"narrator\"]\n",
);

pub(super) fn a_fallback_is_reported_once_however_many_scenes_share_the_block() {
    let temp = released_project(TWO_SCENES);
    let root = temp.path();
    let paths = [(root.join("main.recite"), Trigger::Saved)];
    let mut analyzer = ImpactAnalyzer::default();
    let mut analyze = |text: &str| {
        write_file(root, "main.recite", text);
        let batch = analyzer
            .run(&paths, &BuildControl::new())
            .unwrap_or_else(|Interrupted| panic!("an uncancelled run completes"));
        let [project] = &batch.projects[..] else {
            panic!("one analyzed project: {batch:?}");
        };
        project.clone()
    };

    let edited = analyze(&RELEASED.replace("open_map(town)", "open_map(harbour)"));
    assert_eq!(edited.sources.values().flatten().count(), 1);
    assert!(edited.manifest.is_none());

    // A removed block has no source to point at, so each scene's asset reports it.
    let town = RELEASED
        .find(":: town")
        .unwrap_or_else(|| panic!("town block"));
    let removed = analyze(&RELEASED[..town].replace("-> town", "-> END"));
    let manifest = removed
        .manifest
        .unwrap_or_else(|| panic!("removed blocks are reported on the manifest"));
    assert_eq!(manifest.diagnostics.len(), 2);
}

pub(super) fn removed_block_is_reported_on_the_manifest() {
    let temp = released_project(MANIFEST);
    let root = temp.path();
    let harness = harness_for_root(root);
    let uri = file_uri(&root.join("main.recite"));
    harness.did_open(uri.clone(), 1, RELEASED);

    let town = RELEASED
        .find(":: town")
        .unwrap_or_else(|| panic!("town block"));
    let without_town = RELEASED[..town].replace("-> town", "-> END");
    save(&harness, root, &uri, 2, &without_town);
    let manifest = file_uri(&root.join("recite.project.toml"));
    let published = publication_until(&harness, &manifest, |published| {
        !save_fallbacks(published).is_empty()
    });
    let messages = save_fallbacks(&published)
        .iter()
        .map(|diagnostic| diagnostic.message.as_str())
        .collect::<Vec<_>>();
    assert_eq!(
        messages,
        [
            "4 save points in block `town` from the baseline release fall back: the block was \
             removed or renamed"
        ]
    );
    harness.finish_after_publications();
}

pub(super) fn unavailable_baseline_is_logged() {
    let temp = released_project(&MANIFEST.replace("\"v1\"", "\"v9\""));
    let root = temp.path();
    let harness = harness_for_root(root);
    let uri = file_uri(&root.join("main.recite"));
    harness.did_open(uri, 1, RELEASED);
    let warning = loop {
        let notification = harness.recv_notification_within(Duration::from_secs(120));
        if notification.method == LogMessage::METHOD {
            let params: LogMessageParams = serde_json::from_value(notification.params)
                .unwrap_or_else(|error| panic!("log message: {error}"));
            break params.message;
        }
    };
    assert!(warning.contains("save impact against `v9`"), "{warning}");
    harness.finish_after_publications();
}
