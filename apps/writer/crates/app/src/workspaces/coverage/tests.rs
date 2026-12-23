#![allow(clippy::unwrap_used)]
use super::*;
use crate::navigation::{Target, worker::Job};
use crate::test_support as support;
use recite_compiler::authoring::{PromptSite, ReplyFailure, RunFailure, RunOutcome};
use recite_core::{ChoiceId, SourcePosition, SourceSpan};
use recite_writer_model::{EditOperation, ProjectFixture, Workbench};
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
             [[scenes]]\nid = \"start\"\ntitle = \"Opening\"\nasset = \"build/start.recitec\"\nblock = \"start\"\nparticipants = [\"mara\"]\n\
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
    assert_eq!(
        panel
            .scenes
            .iter()
            .map(|scene| scene.name.as_str())
            .collect::<Vec<_>>(),
        ["Opening", "cellar"],
        "a scene without a title is named by its id"
    );
    assert_eq!(
        gaps(&writer),
        // The cellar is its own scene, out of this one's reach.
        [(
            "Home.".to_owned(),
            "start · offered, never chosen".to_owned()
        )]
    );
    assert_eq!(gaps_heading(panel.gaps()), "1 reply not reached");
    assert!(!writer.coverage_is_stale());
    assert_eq!(writer.status, "Fixtures ran: 1 reply not reached.");
    assert_eq!(
        summary(panel.report().unwrap()),
        "1 fixture · 1 of 1 beat entered · 1 of 1 line said · 1 of 2 replies chosen"
    );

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
    assert_eq!(writer.workspaces.coverage.opened_position, Some(0));
    writer.history_step(false);
    support::finish_navigation(&mut writer, &mut jobs).unwrap();
    assert!(writer.workspaces.screen == Screen::Coverage);
    assert_eq!(
        writer.workspaces.coverage.opened_position,
        Some(0),
        "returning runs the fixtures again and keeps the row opened"
    );
    writer.history_step(true);
    support::finish_navigation(&mut writer, &mut jobs).unwrap();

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
    assert_eq!(gaps(&writer), []);
    assert_eq!(
        writer.workspaces.coverage.opened_position, None,
        "another scene forgets the opened row"
    );
    assert!(!writer.coverage_is_stale());

    writer.run_coverage(Some("start".into()));
    assert!(
        !writer.coverage_blocked(),
        "a running sheet still takes another run"
    );
    writer.run_coverage(Some("cellar".into()));
    support::finish_navigation(&mut writer, &mut jobs).unwrap();
    assert_eq!(writer.workspaces.coverage.scene.as_deref(), Some("cellar"));
    assert!(
        gaps(&writer).is_empty(),
        "the queued run, for the cellar, ran last"
    );
    assert_eq!(writer.status, "Fixtures ran: everything reached.");
}

#[test]
fn an_unreadable_fixture_says_it_did_not_run() {
    assert_eq!(
        not_run_note("fixtures/broken.toml", "expected `=`"),
        "fixtures/broken.toml did not run: expected `=`."
    );
}

#[test]
fn a_line_gone_from_the_script_is_reported_not_opened() {
    let Opened {
        _directory,
        _runtime,
        mut writer,
        mut jobs,
    } = open("\"fixtures/*.toml\"");
    writer.open_project_workspace(Open::Coverage);
    support::finish_navigation(&mut writer, &mut jobs).unwrap();
    if let Some(Outcome::Ran(coverage)) = &mut writer.workspaces.coverage.outcome {
        coverage.gaps[0].item.unit =
            CoverageUnit::Choice(recite_core::ChoiceId::new("zz9zz9z").unwrap());
    }
    writer.open_coverage_item(0);
    assert!(!writer.navigation.busy());
    assert!(writer.workspaces.screen == Screen::Coverage);
    assert!(
        writer.status.contains("no longer in the script"),
        "{}",
        writer.status
    );
}

#[test]
fn an_unentered_beat_says_what_it_stands_for() {
    let scene = concat!(
        ":: start default\n",
        "> @ffee6p8\n",
        "  Where to?\n",
        "  ? @rthh7ab\n",
        "    The dock.\n",
        "    -> END\n",
        "  ? @w4nb2tc\n",
        "    Down.\n",
        "    -> cellar\n",
        ":: cellar\n",
        "> @m2xq7cd\n",
        "  It is dark.\n",
        "> @jern21r\n",
        "  Something breathes.\n",
        "  ? @v1bk3td\n",
        "    Run.\n",
        "    -> END\n",
    );
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("dock.toml");
    fs::write(&path, "[choices]\nffee6p8 = \"rthh7ab\"\n").unwrap();
    let fixtures = [ProjectFixture {
        key: "dock.toml".to_owned(),
        path,
    }];
    let coverage = Workbench::new(scene)
        .unwrap()
        .coverage_request()
        .unwrap()
        .run("start", &[], &fixtures)
        .unwrap();
    let cellar = coverage
        .gaps
        .iter()
        .find(|gap| gap.item.unit.key() == "cellar")
        .unwrap();
    assert_eq!(gap_words(cellar), "cellar");
    assert_eq!(
        gap_context(cellar),
        "Beat never entered · 2 lines and 1 reply inside"
    );
    assert_eq!(
        gaps_heading(std::slice::from_ref(cellar)),
        "1 beat not reached"
    );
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
    let stopped = |fixture, outcome: RunOutcome| {
        run_note(fixture, &outcome).map(|(label, note)| {
            assert_eq!(label, "Stopped early");
            note
        })
    };
    let note = stopped(
        "fixtures/dock.toml",
        RunOutcome::Failed(RunFailure::MissingChoice {
            prompt_keys: vec!["ffee6p8".into()],
        }),
    );
    assert_eq!(
        note.as_deref(),
        Some(
            "fixtures/dock.toml stopped: it has no [choices] entry for ffee6p8. Items it would \
             have reached may be listed as not reached."
        )
    );
    assert_eq!(
        stopped("loop.toml", RunOutcome::StoppedAtLimit { limit: 10_000 }).as_deref(),
        Some(
            "loop.toml stopped after 10,000 steps without reaching the end; check whether its \
             choices lead round a loop. Items it would have reached may be listed as not reached."
        )
    );
    assert_eq!(
        stopped(
            "hub.toml",
            RunOutcome::Failed(RunFailure::ChoicesUsedUp {
                key: "captain_hub".into(),
                listed: 3,
            }),
        )
        .as_deref(),
        Some(
            "hub.toml stopped: prompt captain_hub was reached again, but the fixture's [choices] \
             lists only 3 choices for it; add a choice for each visit. Items it would have reached \
             may be listed as not reached."
        )
    );
    assert_eq!(stopped("dock.toml", RunOutcome::Completed), None);
    let left_over = RunOutcome::Failed(RunFailure::Reply(ReplyFailure::LeftOver {
        replies: vec![ChoiceId::new("rthh7ab").unwrap()],
    }));
    assert_eq!(
        run_note("dock.toml", &left_over),
        Some((
            "Replies left over",
            "dock.toml reached the end without using rthh7ab; remove it, or check the replies \
             before it."
                .into()
        ))
    );
}

#[test]
fn a_fixture_with_the_wrong_replies_says_where_and_what_to_list() {
    let id = |id| ChoiceId::new(id).unwrap();
    let at = |file: &str, line| {
        let start = SourcePosition::new(line, 1).unwrap();
        SourceSpan::new(file, start, None)
    };
    let prompt = || PromptSite {
        location: at("hub.recite", 57),
        choices: vec![id("ask"), id("wait"), id("leave")],
    };
    let not_offered = |offered_at| ReplyFailure::NotOffered {
        prompt: prompt(),
        reply: id("board"),
        offered_at,
    };
    for (failure, expected) in [
        (
            not_offered(Some(at("hub.recite", 20))),
            "the prompt at line 57 of hub.recite offers ask, wait or leave, but the fixture lists \
             board, which belongs to the prompt at line 20",
        ),
        (
            not_offered(Some(at("dock.recite", 4))),
            "the prompt at line 57 of hub.recite offers ask, wait or leave, but the fixture lists \
             board, which belongs to the prompt at line 4 of dock.recite",
        ),
        (
            not_offered(None),
            "the prompt at line 57 of hub.recite offers ask, wait or leave, but the fixture lists \
             board, which the dialogue doesn't have",
        ),
        (
            ReplyFailure::Unavailable {
                prompt: prompt(),
                reply: id("wait"),
            },
            "the fixture lists wait for the prompt at line 57 of hub.recite, but it isn't \
             available on this visit",
        ),
        (
            ReplyFailure::UsedUp {
                prompt: prompt(),
                listed: 0,
            },
            "the fixture has no reply left for the prompt at line 57 of hub.recite; add ask, wait \
             or leave",
        ),
        (
            ReplyFailure::UsedUp {
                prompt: prompt(),
                listed: 1,
            },
            "the prompt at line 57 of hub.recite was reached again, but the fixture lists only 1 \
             reply for it; add ask, wait or leave",
        ),
    ] {
        assert_eq!(
            run_note("hub.toml", &RunOutcome::Failed(RunFailure::Reply(failure))),
            Some((
                "Stopped early",
                format!(
                    "hub.toml stopped: {expected}. Items it would have reached may be listed as \
                     not reached."
                )
            ))
        );
    }
}

#[test]
fn the_empty_sheet_opens_the_project_file_and_says_what_comes_next() {
    let Opened {
        _directory,
        _runtime,
        mut writer,
        mut jobs,
    } = open("");
    writer.open_project_workspace(Open::Coverage);
    support::finish_navigation(&mut writer, &mut jobs).unwrap();
    let (sender, mut requests) = unbounded_channel();
    writer.external.sender = Some(sender);
    writer.open_coverage_manifest();
    let request = requests.try_recv().unwrap();
    assert!(writer.workspaces.coverage.needs_project_file());
    assert_eq!(
        request.path(),
        _directory.path().join("recite.project.toml")
    );
    assert_eq!(
        request.next_step(),
        "Choose Run fixtures to check coverage again"
    );
}
