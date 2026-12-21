//! The coverage sheet's stills and the helpers its scenes share with the transitions.
use super::*;

pub(super) fn coverage(record: &mut Recorder, variant: Variant) {
    for (id, title, intent, fixtures, extra, after) in [
        (
            "tools.coverage",
            "Coverage",
            "What the project's fixtures never reach from the chosen scene, each opening its line; one fixture stops because it lists too few replies.",
            true,
            NO_EXTRA,
            Coverage::Ran,
        ),
        (
            "tools.coverage.opened",
            "Coverage, after opening a gap",
            "Back from the script: the row last opened keeps its mark and takes focus.",
            true,
            NO_EXTRA,
            Coverage::Opened,
        ),
        (
            "tools.coverage.stale",
            "Coverage, out of date",
            "The list after the script changed beneath it, with the banner that runs it again.",
            true,
            NO_EXTRA,
            Coverage::Stale,
        ),
        (
            "tools.coverage.reached",
            "Coverage, everything reached",
            "A scene whose every beat, line and reply the fixtures reach.",
            true,
            NO_EXTRA,
            Coverage::Reached,
        ),
        (
            "tools.coverage.problems",
            "Coverage, fixtures with problems",
            "Beside the hub fixture that stops, one whose scene ends with replies left over and one naming a scene the project lacks.",
            true,
            &[
                (
                    "fixtures/over.toml",
                    "[dialogue]\nscene = \"relay\"\nchoices = [\"leave_desk\", \"ask_station\"]\n",
                ),
                ("fixtures/cellar.toml", "[dialogue]\nscene = \"cellar\"\n"),
            ],
            Coverage::Ran,
        ),
        (
            "tools.coverage.none",
            "Coverage, no fixtures",
            "Empty state: scenes to start from but no fixtures selected in the project file.",
            false,
            NO_EXTRA,
            Coverage::Ran,
        ),
    ] {
        record.scene(
            &Meta {
                id,
                group: "Workspaces",
                title,
                intent,
            },
            |record| {
                let directory = sample();
                coverage_project(directory.path(), fixtures);
                for (file, text) in extra {
                    fs::write(directory.path().join(file), text).expect("extra fixture");
                }
                let mut stage = stage(
                    App::with_writer(open(directory.path(), "relay_hub.recite")),
                    variant,
                );
                command(&mut stage, WriterCommand::Coverage);
                navigated(&mut stage);
                match after {
                    Coverage::Ran => {}
                    Coverage::Opened => {
                        stage.act(|app| {
                            if let Some(writer) = app.writer.as_mut() {
                                writer.open_coverage_item(1);
                            }
                        });
                        navigated(&mut stage);
                        command(&mut stage, WriterCommand::Back);
                        navigated(&mut stage);
                    }
                    Coverage::Stale => {
                        stage.act(|app| {
                            if let Some(writer) = app.writer.as_mut() {
                                writer.return_to_writing();
                                writer.edit_beat(0);
                            }
                        });
                        draft(&mut stage, "Take a number. Take a bucket.");
                        command(&mut stage, WriterCommand::Apply);
                        navigated(&mut stage);
                        // Returning to the sheet keeps the earlier list, which is the stale state.
                        stage.act(|app| {
                            if let Some(writer) = app.writer.as_mut() {
                                writer.workspaces.screen = crate::workspaces::Screen::Coverage;
                            }
                        });
                    }
                    Coverage::Reached => {
                        stage.act(|app| {
                            if let Some(writer) = app.writer.as_mut() {
                                writer.run_coverage(Some("harbour".into()));
                            }
                        });
                        navigated(&mut stage);
                    }
                }
                if stage.state().writer.as_ref().is_none_or(|writer| {
                    writer.workspaces.screen != crate::workspaces::Screen::Coverage
                }) {
                    stage
                        .warnings
                        .push("the coverage sheet is not showing".into());
                }
                stage.shot(record, title);
            },
        );
    }
}

/// Settle until the pending navigation, such as a coverage run, has been accepted.
pub(super) fn navigated<V: WidgetView<App, Widget = Passthrough>>(stage: &mut Stage<App, V>) {
    for _ in 0..200 {
        if stage
            .state()
            .writer
            .as_ref()
            .is_none_or(|writer| !writer.navigation.busy())
        {
            return;
        }
        stage.settle();
    }
    stage.warnings.push("navigation did not finish".into());
}

/// Two scenes to start from and, with `fixtures`, two for the hub, one leaving and one stopping
/// there, and one for the harbour.
pub(super) fn coverage_project(path: &Path, fixtures: bool) {
    let manifest = fs::read_to_string(path.join("recite.project.toml")).expect("sample manifest");
    let discovery = if fixtures {
        "[discovery]\nfixtures = [\"fixtures/*.toml\"]\n"
    } else {
        ""
    };
    fs::write(
        path.join("recite.project.toml"),
        format!(
            "{manifest}{discovery}\
             [[scenes]]\nid = \"relay\"\ntitle = \"Relay Hub\"\nasset = \"build/relay.recitec\"\nblock = \"relay_desk\"\nparticipants = [\"mara\"]\n\
             [[scenes]]\nid = \"harbour\"\nasset = \"build/harbour.recitec\"\nblock = \"harbour\"\nparticipants = [\"mara\"]\n"
        ),
    )
    .expect("coverage manifest");
    if fixtures {
        fs::create_dir(path.join("fixtures")).expect("fixtures folder");
        fs::write(
            path.join("fixtures/leave.toml"),
            "[dialogue]\nscene = \"relay\"\nchoices = [\"leave_desk\"]\n",
        )
        .expect("leaving fixture");
        fs::write(
            path.join("fixtures/history.toml"),
            "[dialogue]\nscene = \"relay\"\nchoices = [\"ask_station\", \"ask_names\"]\n",
        )
        .expect("stopping fixture");
        fs::write(
            path.join("fixtures/harbour.toml"),
            "[dialogue]\nscene = \"harbour\"\n",
        )
        .expect("harbour fixture");
    }
}

const NO_EXTRA: &[(&str, &str)] = &[];

/// What a coverage scene does after the first run.
#[derive(Clone, Copy)]
enum Coverage {
    Ran,
    Opened,
    Stale,
    Reached,
}
