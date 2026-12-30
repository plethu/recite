use super::*;
use crate::test_support::csv_review;
use serde_json::json;
use std::fs;

#[cfg(unix)]
#[tokio::test]
async fn mapped_preview_only_trusts_errors_from_a_complete_matching_cli_response() {
    use std::os::unix::fs::PermissionsExt;

    let dir = tempfile::tempdir().unwrap();
    let cli = dir.path().join("recite");
    let mapping = dir.path().join("fields.json");
    let input = dir.path().join("dialogue.csv");
    fs::write(
        &cli,
        r#"#!/bin/sh
[ "$1" = import ] && [ "$4" = --from ] && [ "$5" = csv ] && [ "$6" = --mapping ] || exit 1
cat "$7" "$8"
exit 1
"#,
    )
    .unwrap();
    fs::set_permissions(&cli, fs::Permissions::from_mode(0o755)).unwrap();
    let started = json!({"version":1,"command":"import","sequence":0,"event":"command.started"});
    fs::write(&mapping, format!("{started}\n")).unwrap();
    let error = json!({
        "version":1,"command":"import","sequence":1,"event":"command.error","exit_code":1,"status":"failure",
        "error":{"code":"read","category":"io","operation":"read","path":{"encoding":"utf8","value":"dialogue.csv"}}
    });
    let preview = async |response: String| {
        fs::write(&input, response).unwrap();
        let (_sender, cancel) = oneshot::channel();
        Job {
            source: Source {
                cli: Cli::for_test(&cli),
                direction: Direction::Import,
                path: input.clone(),
                mapping: Some(mapping.clone()),
            },
            operation: Operation::Preview(Some(Format::Csv)),
            cancel,
        }
        .run()
        .await
        .err()
        .expect("preview must fail")
    };
    let message = preview(error.to_string()).await;
    assert!(message.contains("dialogue.csv"));
    assert!(message.contains("you can read it"));
    for (key, value) in [
        ("command", json!("export")),
        ("version", json!(2)),
        ("sequence", json!(0)),
        ("exit_code", json!(2)),
        ("status", json!("success")),
        ("event", json!("unknown")),
    ] {
        let mut malformed = error.clone();
        malformed[key] = value;
        assert_eq!(preview(malformed.to_string()).await, incompatible());
    }
    assert_eq!(preview(format!("{error}\n{error}")).await, incompatible());
    assert_eq!(preview(String::new()).await, incompatible());
}

#[test]
fn detection_errors_offer_a_way_forward_even_without_a_path() {
    for (code, advice) in [
        ("import_inputs_missing", "Choose a file"),
        ("import_formats_mixed", "Select a format"),
        ("import_format_unknown", "Select the source format"),
        ("write", "destination folder"),
        ("import", "Run the Recite CLI"),
    ] {
        let message = command_error(serde_json::from_value(json!(code)).unwrap(), None);
        assert!(
            message.contains(code) && message.contains(advice),
            "{message}"
        );
    }
}

#[test]
fn newly_reported_loss_requires_another_confirmation() {
    let reviewed = csv_review(Outcome::Exact).unwrap();
    let mut actual = csv_review(Outcome::Partial).unwrap();
    actual.written = true;
    let approval = reviewed.approval().unwrap();
    let dir = tempfile::tempdir().unwrap();
    let staged = dir.path().join("staged");
    let requested = dir.path().join("requested");
    fs::create_dir(&staged).unwrap();
    fs::write(staged.join("dialogue"), "conversion with a new loss").unwrap();
    assert!(matches!(
        publication(Ok(actual), &approval, &staged, &requested).unwrap(),
        Finished::Changed(_)
    ));
    assert!(!requested.exists());
}

#[test]
fn publishing_refuses_existing_empty_folders_and_preserves_the_stage() {
    let folder = tempfile::tempdir().unwrap();
    let staged = folder.path().join("stage");
    let output = folder.path().join("output");
    fs::create_dir(&staged).unwrap();
    fs::create_dir(&output).unwrap();
    fs::write(staged.join("scene"), "previewed").unwrap();
    assert_eq!(
        publish(&staged, &output).unwrap_err().kind(),
        std::io::ErrorKind::AlreadyExists
    );
    assert!(staged.join("scene").exists());
    assert_eq!(fs::read_dir(output).unwrap().count(), 0);
}

#[tokio::test]
#[ignore = "requires RECITE_WRITER_CLI pointing to the compatible Recite binary"]
async fn conversion_round_trip_with_real_cli() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    let story = root.join("yarn");
    fs::create_dir(&story).unwrap();
    fs::write(
        story.join("Dock.yarnproject"),
        r#"{
        "sourceFiles": ["**/*.yarn"],
        "baseLanguage": "en",
        "localisation": {"fr": {"strings": "fr.csv"}}
    }"#,
    )
    .unwrap();
    fs::write(
        story.join("dock.yarn"),
        "title: Start\n---\nThe ferry is here. #line:ferry\n===\n",
    )
    .unwrap();
    fs::write(story.join("fr.csv"),
        "language,id,text,file,node,lineNumber,lock,comment\nfr,line:ferry,Le ferry arrive.,dock.yarn,Start,3,,\n",
    ).unwrap();
    let source = Source {
        cli: Cli::default(),
        direction: Direction::Import,
        path: story.clone(),
        mapping: None,
    };
    let reviewed = run_cli(&source, None, None, false).await.unwrap();
    assert_eq!(reviewed.format, Format::Yarn);
    assert_eq!(reviewed.outcome, Outcome::Exact);
    assert_eq!(reviewed.languages, ["fr"]);
    let output = root.join("imported");
    let (cancel, mut rx) = oneshot::channel();
    assert!(!output.exists());
    assert!(matches!(
        write(&source, &output, &reviewed.approval().unwrap(), &mut rx)
            .await
            .unwrap(),
        Finished::Written(_)
    ));
    assert!(
        fs::read_to_string(output.join("locales/fr.po"))
            .unwrap()
            .contains("Le ferry arrive.")
    );

    let source = Source {
        cli: Cli::default(),
        direction: Direction::Export,
        path: output.clone(),
        mapping: None,
    };
    let reviewed = run_cli(&source, Some(Format::Yarn), None, false)
        .await
        .unwrap();
    assert_eq!(reviewed.outcome, Outcome::Exact);
    assert!(reviewed.files.iter().any(|path| path == "locales/fr.csv"));
    let exported = root.join("exported");
    assert!(!exported.exists());
    for (path, before, after) in [
        (
            "src/dock.recite",
            "The ferry is here.",
            "The ferry is late.",
        ),
        ("locales/fr.po", "Le ferry arrive.", "Le ferry attend."),
    ] {
        let file = output.join(path);
        let original = fs::read_to_string(&file).unwrap();
        assert!(original.contains(before));
        fs::write(&file, original.replace(before, after)).unwrap();
        let changed = write(&source, &exported, &reviewed.approval().unwrap(), &mut rx)
            .await
            .unwrap();
        assert!(matches!(changed, Finished::Changed(_)), "{path}");
        assert!(!exported.exists());
        fs::write(file, original).unwrap();
    }
    assert!(matches!(
        write(&source, &exported, &reviewed.approval().unwrap(), &mut rx)
            .await
            .unwrap(),
        Finished::Written(_)
    ));
    assert!(
        fs::read_to_string(exported.join("locales/fr.csv"))
            .unwrap()
            .contains("Le ferry arrive.")
    );
    assert!(
        write(&source, &exported, &reviewed.approval().unwrap(), &mut rx)
            .await
            .err()
            .unwrap()
            .contains("already exists")
    );
    assert!(destination(&output, &output.join("nested")).is_err());
    assert!(
        fs::read_to_string(story.join("dock.yarn"))
            .unwrap()
            .contains("#line:ferry")
    );
    drop(cancel);
}

#[tokio::test]
#[ignore = "requires RECITE_WRITER_CLI pointing to the compatible Recite binary"]
async fn changed_partial_invalid_and_cancelled_conversions_with_real_cli() {
    let dir = tempfile::tempdir().unwrap();
    let source = Source {
        cli: Cli::default(),
        direction: Direction::Import,
        path: dir.path().join("cave.ink"),
        mapping: None,
    };
    fs::write(&source.path, "The lamp is lit.\n-> END\n").unwrap();
    let first = run_cli(&source, Some(Format::Ink), None, false)
        .await
        .unwrap();
    assert_eq!(first.outcome, Outcome::Exact);
    let output = dir.path().join("imported");
    fs::write(
        &source.path,
        include_str!("../../../../../../crates/recite-import/tests/fixtures/ink/conditions.ink"),
    )
    .unwrap();
    let (cancel, mut rx) = oneshot::channel();
    let Finished::Changed(changed) = write(&source, &output, &first.approval().unwrap(), &mut rx)
        .await
        .unwrap()
    else {
        panic!("changed preview must return for review");
    };
    assert_eq!(changed.outcome, Outcome::Partial);
    assert!(!changed.findings.is_empty());
    assert!(!output.exists());
    assert_eq!(fs::read_dir(dir.path()).unwrap().count(), 1);
    assert!(matches!(
        write(&source, &output, &changed.approval().unwrap(), &mut rx)
            .await
            .unwrap(),
        Finished::Written(_)
    ));
    let broken = Source {
        cli: Cli::default(),
        direction: Direction::Import,
        path: dir.path().join("broken.yarn"),
        mapping: None,
    };
    fs::write(&broken.path, "title: Dock\n---\nHello\n").unwrap();
    let invalid = run_cli(&broken, None, None, false).await.unwrap();
    assert_eq!(invalid.outcome, Outcome::Invalid);
    assert!(invalid.approval().is_none());

    cancel.send(()).unwrap();
    let cancelled = Job {
        source: broken,
        operation: Operation::Preview(None),
        cancel: rx,
    }
    .run()
    .await
    .unwrap();
    assert!(matches!(cancelled, Finished::Cancelled));
}

#[test]
fn an_articy_manifest_can_be_reviewed_but_is_not_an_export_target() {
    let mut data = serde_json::to_value(csv_review(Outcome::Exact).unwrap().data.as_ref()).unwrap();
    data["report"]["family"] = json!("articy");
    let review = Review::read(
        serde_json::from_value(data).unwrap(),
        recite_protocol::ResultStatus::Success,
        Direction::Import,
        None,
    )
    .unwrap();
    assert_eq!(review.format.label(), "articy:draft X");
    assert_eq!(review.languages, ["fr"]);
    assert!(!Format::PROJECT.contains(&review.format));
    assert!(!review.format.accepts_mapping());
}

#[cfg(unix)]
#[tokio::test]
async fn cancelling_a_stalled_write_discards_staging_and_allows_retry() {
    for direction in [Direction::Import, Direction::Export] {
        cancel_and_retry(direction).await;
    }
}

#[cfg(unix)]
async fn cancel_and_retry(direction: Direction) {
    use std::{os::unix::fs::PermissionsExt, time::Duration};
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    let cli = root.join("recite");
    let source = root.join("story");
    fs::create_dir(&source).unwrap();
    fs::write(&cli, r#"#!/bin/sh
root=$(dirname "$0")
project=null
disposition='"outcome":"previewed","suggested_output":{"encoding":"utf8","value":"out"},"write_command":"recite export"'
if [ "$6" = --output ]; then
    mkdir "$7" || exit 1
    echo sample > "$7/story.yarn"
    if [ ! -e "$root/started" ]; then
        touch "$root/started"
        exec sleep 30
    fi
    project='{"encoding":"utf8","value":"out"}'
    disposition='"outcome":"written","project":'$project
fi
if [ "$1" = import ]; then
    report='{"family":"yarn","format_version":2,"status":"complete","items":[],"native_diagnostics":[],"speakers":[],"files":[]}'
    disposition='"project":'$project
else
    disposition='"target":"yarn","diagnostics":[],"source_root":{"encoding":"utf8","value":"story"},'$disposition
    report='{"format_version":1,"starts":[],"files":[],"game_files":[],"content_digest":"0000000000000000000000000000000000000000000000000000000000000000","items":[]}'
fi
cat <<JSON
{"version":1,"command":"$1","sequence":0,"event":"command.started"}
{"version":1,"command":"$1","sequence":1,"event":"command.result","exit_code":0,"status":"success","data":{$disposition,"report":$report}}
JSON
"#).unwrap();
    fs::set_permissions(&cli, fs::Permissions::from_mode(0o755)).unwrap();
    let source = Source {
        cli: Cli::for_test(&cli),
        direction,
        path: source,
        mapping: None,
    };
    let approval = run_cli(&source, Some(Format::Yarn), None, false)
        .await
        .unwrap()
        .approval()
        .unwrap();
    let output = root.join("published");
    let unrelated = root.join(".recite-conversion-existing.project");
    fs::create_dir(&unrelated).unwrap();
    fs::write(unrelated.join("keep"), "unrelated").unwrap();
    let (cancel, mut rx) = oneshot::channel();
    let interrupt = async {
        while !root.join("started").exists() {
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
        cancel.send(()).unwrap();
    };
    let result = tokio::time::timeout(Duration::from_secs(5), async {
        tokio::join!(write(&source, &output, &approval, &mut rx), interrupt).0
    })
    .await
    .expect("cancellation must not wait for the CLI")
    .unwrap();
    assert!(matches!(result, Finished::Cancelled));
    assert!(!output.exists());
    assert_eq!(fs::read_dir(root).unwrap().count(), 4);
    assert_eq!(
        fs::read_to_string(unrelated.join("keep")).unwrap(),
        "unrelated"
    );
    let (_sender, mut rx) = oneshot::channel();
    let retried = write(&source, &output, &approval, &mut rx).await.unwrap();
    assert!(matches!(retried, Finished::Written(_)));
    assert_eq!(
        fs::read_to_string(output.join("story.yarn")).unwrap(),
        "sample\n"
    );
}
