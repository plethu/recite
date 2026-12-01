#![allow(clippy::unwrap_used)]
use super::*;
use crate::navigation::{Target, worker::Job};
use crate::test_support as support;
use recite_writer_model::EditOperation;
use std::fs;
use tokio::{
    runtime::Runtime,
    sync::mpsc::{UnboundedReceiver, unbounded_channel},
};

const SOURCE: &str = concat!(
    ":: start default\n",
    "> @ffee6p8\n",
    "  Where to?\n",
    "  ? @rthh7ab\n",
    "    The dock.\n",
    "    -> END\n",
    "  ? @kq3mz8a\n",
    "    Home.\n",
    "    -> END\n",
    ":: cellar\n",
    "> @m2xq7cd\n",
    "  It is dark.\n",
    "-> END\n",
);

fn project(fixtures: &str) -> tempfile::TempDir {
    let directory = support::project(SOURCE).unwrap();
    fs::write(
        directory.path().join("recite.project.toml"),
        format!(
            "format_version = 1\n[project]\ncontent_set = \"test\"\nversion = \"1\"\nschema = \"schema.json\"\n\
             [discovery]\nfixtures = [{fixtures}]\n\
             [[scenes]]\nid = \"start\"\nasset = \"build/start.recitec\"\nblock = \"start\"\nparticipants = [\"mara\"]\n\
             [[scenes]]\nid = \"cellar\"\nasset = \"build/cellar.recitec\"\nblock = \"cellar\"\nparticipants = [\"mara\"]\n"
        ),
    )
    .unwrap();
    fs::write(
        directory.path().join("schema.json"),
        r#"{"schema_version":1,"speakers":{"mara":{"display_name":"Mara"}}}"#,
    )
    .unwrap();
    fs::create_dir(directory.path().join("fixtures")).unwrap();
    fs::write(
        directory.path().join("fixtures/dock.toml"),
        "[choices]\nffee6p8 = \"rthh7ab\"\n",
    )
    .unwrap();
    directory
}

struct Opened {
    _directory: tempfile::TempDir,
    _runtime: Runtime,
    writer: Writer,
    jobs: UnboundedReceiver<Job>,
}

fn open(fixtures: &str) -> Opened {
    let directory = project(fixtures);
    let mut writer = support::open(&directory).unwrap();
    let runtime = Runtime::new().unwrap();
    let (sender, jobs) = unbounded_channel();
    writer.navigation.sender = Some(sender);
    writer.navigation.runtime = Some(runtime.handle().clone());
    Opened {
        _directory: directory,
        _runtime: runtime,
        writer,
        jobs,
    }
}

fn gaps(writer: &Writer) -> Vec<(String, String)> {
    writer
        .workspaces
        .coverage
        .gaps()
        .iter()
        .map(|gap| (gap_words(gap), gap_context(gap)))
        .collect()
}

#[test]
fn coverage_lists_what_the_project_fixtures_miss_from_the_first_scene() {
    let Opened {
        _directory,
        _runtime,
        mut writer,
        mut jobs,
    } = open("\"fixtures/*.toml\"");
    writer.open_project_workspace(Open::Coverage);
    support::finish_navigation(&mut writer, &mut jobs).unwrap();

    assert!(
        writer.workspaces.screen == Screen::Coverage,
        "{}",
        writer.status
    );
    let panel = &writer.workspaces.coverage;
    assert_eq!(panel.scene.as_deref(), Some("start"));
    assert_eq!(panel.scenes.len(), 2);
    assert_eq!(
        gaps(&writer),
        // The cellar is its own scene, out of this one's reach.
        [(
            "Home.".to_owned(),
            "Start · offered, never chosen".to_owned()
        )]
    );
    assert!(!writer.coverage_is_stale());

    writer.open_coverage_item(0);
    support::finish_navigation(&mut writer, &mut jobs).unwrap();
    assert!(
        writer.workspaces.screen == Screen::Write,
        "{}",
        writer.status
    );
    assert_eq!(
        writer
            .reading
            .selected_passage()
            .map(|passage| passage.id.as_str()),
        Some("kq3mz8a")
    );

    writer.change(|model| {
        model.set_draft("Back home.".into());
        Ok(())
    });
    writer.navigate(Target::Edit(EditOperation::Apply));
    support::finish_navigation(&mut writer, &mut jobs).unwrap();
    assert!(writer.coverage_is_stale());

    writer.run_coverage(Some("cellar".into()));
    support::finish_navigation(&mut writer, &mut jobs).unwrap();
    assert!(writer.workspaces.screen == Screen::Coverage);
    assert_eq!(writer.workspaces.coverage.scene.as_deref(), Some("cellar"));
    assert!(gaps(&writer).is_empty());
    assert!(!writer.coverage_is_stale());
}

#[test]
fn coverage_without_fixtures_says_where_they_go() {
    let Opened {
        _directory,
        _runtime,
        mut writer,
        mut jobs,
    } = open("");
    writer.open_project_workspace(Open::Coverage);
    support::finish_navigation(&mut writer, &mut jobs).unwrap();
    assert!(writer.workspaces.screen == Screen::Coverage);
    assert!(matches!(
        writer.workspaces.coverage.outcome,
        Some(Outcome::NoFixtures)
    ));
}

#[test]
fn a_stopped_fixture_says_what_it_lacks() {
    let note = run_note(
        "fixtures/dock.toml",
        &RunOutcome::Failed(RunFailure::MissingChoice {
            prompt_keys: vec!["ffee6p8".into()],
        }),
    );
    assert_eq!(
        note.as_deref(),
        Some("fixtures/dock.toml stopped: it has no [choices] entry for ffee6p8.")
    );
    assert_eq!(
        run_note("loop.toml", &RunOutcome::StoppedAtLimit { limit: 10_000 }).as_deref(),
        Some("loop.toml stopped after 10,000 steps without reaching the end.")
    );
    assert_eq!(run_note("dock.toml", &RunOutcome::Completed), None);
}
