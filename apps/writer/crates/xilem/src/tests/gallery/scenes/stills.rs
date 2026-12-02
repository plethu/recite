//! One frame per state: empty and representative data on every surface.
use super::*;
use crate::workspaces::tests::ToolDriver;

pub(in crate::tests::gallery) fn stills(record: &mut Recorder, variant: Variant) {
    record.scene(
        Meta {
            id: "start.welcome",
            group: "Start",
            title: "Welcome, no project",
            intent: "First launch: the only surface before any project exists. Judge invitation, hierarchy and the print identity.",
        },
        |record| stage(App::empty(), variant).shot(record, "Welcome"),
    );
    record.scene(
        Meta {
            id: "start.create",
            group: "Start",
            title: "Welcome, creating a project",
            intent: "The create form with nothing typed yet: field labels, guidance and the disabled primary action.",
        },
        |record| {
            let mut stage = stage(App::empty(), variant);
            stage.act(|app| app.choose_project_action(true));
            stage.shot(record, "Create form, empty");
        },
    );
    record.scene(
        Meta {
            id: "script.starter",
            group: "Script",
            title: "Script, new starter project",
            intent: "Empty state a new writer meets right after creating a project.",
        },
        |record| {
            let directory = starter();
            let writer = open(&directory.path().join("harbour"), "");
            stage(App::with_writer(writer), variant).shot(record, "Starter scene");
        },
    );
    record.scene(
        Meta {
            id: "script.empty-beat",
            group: "Script",
            title: "Script, beat with nothing written",
            intent: "Empty beat placeholder and the invitation to write the first line.",
        },
        |record| {
            stage(App::with_writer(examples("empty_beat.recite")), variant)
                .shot(record, "Empty beat");
        },
    );
    record.scene(
        Meta {
            id: "script.blank-scene",
            group: "Script",
            title: "Script, scene with no beats",
            intent: "A scene that is not valid yet: how the problem and its fix are presented.",
        },
        |record| {
            stage(App::with_writer(examples("blank_scene.recite")), variant)
                .shot(record, "Blank scene");
        },
    );
    record.scene(
        Meta {
            id: "script.sample",
            group: "Script",
            title: "Script, representative scene",
            intent: "Everyday reading and writing in a branching hub: speakers, replies, destinations, effects.",
        },
        |record| {
            let directory = sample();
            stage(App::with_writer(open(directory.path(), "relay_hub.recite")), variant)
                .shot(record, "Relay hub beat");
        },
    );
    record.scene(
        Meta {
            id: "script.draft",
            group: "Script",
            title: "Script, unapplied draft",
            intent: "Dirty state: how pending, unsaved work is signalled without alarm.",
        },
        |record| {
            let directory = sample();
            let mut stage = stage(
                App::with_writer(open(directory.path(), "relay_hub.recite")),
                variant,
            );
            draft(
                &mut stage,
                "If you're here about the transmitter, it's fixed. Mostly.",
            );
            stage.shot(record, "Draft pending");
        },
    );
    record.scene(
        Meta {
            id: "script.focus",
            group: "Script",
            title: "Script, focus mode",
            intent: "Long-session writing with chrome reduced.",
        },
        |record| {
            let directory = sample();
            let mut stage = stage(
                App::with_writer(open(directory.path(), "relay_hub.recite")),
                variant,
            );
            command(&mut stage, WriterCommand::Focus);
            stage.shot(record, "Focus mode");
        },
    );
    record.scene(
        Meta {
            id: "script.galley",
            group: "Script",
            title: "Script, galley at a later beat",
            intent: "The continuous scene: a later beat brought to the top under the running head, read-only beats around it, and a focused beat heading.",
        },
        |record| {
            let directory = sample();
            let mut stage = stage(
                App::with_writer(open(directory.path(), "relay_hub.recite")),
                variant,
            );
            stage.act(|app| {
                if let Some(writer) = app.writer.as_mut() {
                    writer.edit_beat(5);
                }
            });
            stage.shot(record, "Station history under the running head");
            stage.focus("Edit beat Station Answer, 7 of 9");
            stage.shot(record, "Next beat heading focused");
            // A continuation sits in the destination column whether or not its beat is mounted.
            stage.harness.focus_on(None);
            stage.act(|app| {
                if let Some(writer) = app.writer.as_mut() {
                    writer.edit_beat(3);
                }
            });
            stage.shot(record, "Pump House continues to Courier Route");
        },
    );
    record.scene(
        Meta {
            id: "script.long-scene",
            group: "Script",
            title: "Script, a long scene's beat list",
            intent: "A scene of forty beats lists them in a scrolling list under its row, a half row showing there are more, kept on the selected later beat; then a beat row focused.",
        },
        |record| {
            let directory = sample();
            let watches = (1..=40)
                .map(|watch| {
                    let next = if watch == 40 {
                        "END".to_string()
                    } else {
                        format!("watch_{}", watch + 1)
                    };
                    format!(":: watch_{watch}\n> @watch{watch:03}\n  Watch {watch} on the pier.\n-> {next}\n")
                })
                .collect::<String>();
            fs::write(directory.path().join("harbour.recite"), watches).expect("long scene");
            let mut stage = stage(
                App::with_writer(open(directory.path(), "harbour.recite")),
                variant,
            );
            stage.act(|app| {
                if let Some(writer) = app.writer.as_mut() {
                    writer.edit_beat(23);
                }
            });
            stage.shot(record, "Watch 24 kept in view");
            stage.focus("Watch 22");
            stage.shot(record, "A beat row focused");
        },
    );
    record.scene(
        Meta {
            id: "script.marks",
            group: "Script",
            title: "Script, margin marks",
            intent: "Unsaved work and a problem beside the beat, repeated in the scene list: the halftone dot, the error wedge, the crop marks.",
        },
        |record| {
            let directory = sample();
            // A reply that leads nowhere gives the next beat a problem.
            fs::write(
                directory.path().join("relay_hub.recite"),
                RELAY.replacen("-> pump_house", "-> pump_room", 1),
            )
            .expect("broken sample scene");
            let mut stage = stage(
                App::with_writer(open(directory.path(), "relay_hub.recite")),
                variant,
            );
            stage.act(|app| {
                if let Some(writer) = app.writer.as_mut() {
                    writer.edit_beat(1);
                }
            });
            draft(&mut stage, "I'm looking for the courier. Have you seen her?");
            stage.shot(record, "Unsaved line beside a problem wedge");
        },
    );
    record.scene(
        Meta {
            id: "script.small-type",
            group: "Script",
            title: "Script, smallest reading size",
            intent: "The galley grid at the smallest reading size: margin, measure and destination columns keep their proportions and floors.",
        },
        |record| {
            let directory = sample();
            let mut app = App::with_writer(open(directory.path(), "relay_hub.recite"));
            let presentation = &mut app.preferences.config.writer.presentation;
            if let Ok(small) = presentation.with_value(WriterPresentationField::ReadingSize, 14) {
                *presentation = small;
            }
            stage(app, variant).shot(record, "Relay hub at 14px");
        },
    );
    record.scene(
        Meta {
            id: "map.sample",
            group: "Map",
            title: "Map, branching scene",
            intent: "How beats branch and return; card legibility and connection clarity.",
        },
        |record| {
            let directory = sample();
            let mut stage = stage(
                App::with_writer(open(directory.path(), "floodgate_waterfall.recite")),
                variant,
            );
            command(&mut stage, WriterCommand::Map);
            stage.shot(record, "Floodgate map");
        },
    );
    record.scene(
        Meta {
            id: "map.split",
            group: "Map",
            title: "Split, script beside map",
            intent: "Two panes sharing the window: balance, divider and which pane leads.",
        },
        |record| {
            let directory = sample();
            let mut stage = stage(
                App::with_writer(open(directory.path(), "relay_hub.recite")),
                variant,
            );
            command(&mut stage, WriterCommand::Split);
            stage.shot(record, "Split workspace");
        },
    );
    record.scene(
        Meta {
            id: "source.repair",
            group: "Script",
            title: "Source needing repair",
            intent: "Malformed source: Writer hands repair to the external editor. Judge clarity and calm.",
        },
        |record| {
            let directory = sample();
            fs::write(directory.path().join("broken.recite"), ":: broken default\n->\n").expect("broken scene");
            stage(App::with_writer(open(directory.path(), "broken.recite")), variant)
                .shot(record, "Repair in your editor");
        },
    );
    for (id, title, intent, screen, document) in [
        (
            "preview.start",
            "Preview, before a run",
            "A trial of the scene that never runs game effects.",
            Screen::Preview,
            "relay_hub.recite",
        ),
        (
            "localise.beat",
            "Localise, beat with a catalogue",
            "Side-by-side translation with translated, variant and missing entries.",
            Screen::Localise,
            "harbour.recite",
        ),
        (
            "localise.queue",
            "Translations queue",
            "The catalogue work queue and its filters.",
            Screen::Translations,
            "harbour.recite",
        ),
        (
            "tools.build",
            "Build",
            "Producing game data and reporting the result.",
            Screen::Build,
            "relay_hub.recite",
        ),
        (
            "tools.rename",
            "Rename",
            "The fallback after a refused rename: the beat is fixed text, its new id prefilled, and the report says why.",
            Screen::Rename,
            "relay_hub.recite",
        ),
        (
            "tools.declarations",
            "Declarations",
            "Schema speakers, effects and variables.",
            Screen::Declarations,
            "relay_hub.recite",
        ),
        (
            "tools.disk",
            "Disk changes",
            "Changes made outside Writer, offered for explicit comparison.",
            Screen::Disk,
            "relay_hub.recite",
        ),
        (
            "tools.updates",
            "Source updates",
            "Catalogue entries whose source text changed.",
            Screen::Updates,
            "harbour.recite",
        ),
    ] {
        record.scene(
            Meta {
                id,
                group: "Workspaces",
                title,
                intent,
            },
            |record| {
                let directory = sample();
                let mut stage = stage(App::with_writer(open(directory.path(), document)), variant);
                let mut location = located(screen, document);
                if matches!(
                    screen,
                    Screen::Localise | Screen::Translations | Screen::Updates
                ) {
                    location.catalogue = Some("fr.po".into());
                }
                if matches!(screen, Screen::Disk) {
                    // Another editor changes the source after Writer read it, so the comparison
                    // has a difference to show side by side.
                    let path = directory.path().join(document);
                    let source = std::fs::read_to_string(&path).expect("sample source");
                    let changed = source.replace("take a bucket.", "bring your own bucket.");
                    assert_ne!(changed, source, "the sample's line to change");
                    std::fs::write(&path, changed).expect("changed sample source");
                }
                visit(&mut stage, location);
                if matches!(screen, Screen::Rename) {
                    refuse_rename(&mut stage);
                }
                stage.shot(record, title);
            },
        );
    }
    for (id, title, intent, fixtures, after) in [
        (
            "tools.coverage",
            "Coverage",
            "What the project's fixtures never reach from the chosen scene, each opening its line; one hub fixture runs until the step limit.",
            true,
            Coverage::Ran,
        ),
        (
            "tools.coverage.opened",
            "Coverage, after opening a gap",
            "Back from the script: the row last opened keeps its mark and takes focus.",
            true,
            Coverage::Opened,
        ),
        (
            "tools.coverage.stale",
            "Coverage, out of date",
            "The list after the script changed beneath it, with the banner that runs it again.",
            true,
            Coverage::Stale,
        ),
        (
            "tools.coverage.reached",
            "Coverage, everything reached",
            "A scene whose every beat, line and reply the fixtures reach.",
            true,
            Coverage::Reached,
        ),
        (
            "tools.coverage.none",
            "Coverage, no fixtures",
            "Empty state: scenes to start from but no fixtures selected in the project file.",
            false,
            Coverage::Ran,
        ),
    ] {
        record.scene(
            Meta {
                id,
                group: "Workspaces",
                title,
                intent,
            },
            |record| {
                let directory = sample();
                coverage_project(directory.path(), fixtures);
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
                if stage.state.writer.as_ref().is_none_or(|writer| {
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
    record.scene(
        Meta {
            id: "localise.none",
            group: "Workspaces",
            title: "Localise, no catalogue yet",
            intent: "Empty state: a project with nothing to translate into yet.",
        },
        |record| {
            let directory = starter();
            let mut stage = stage(
                App::with_writer(open(&directory.path().join("harbour"), "")),
                variant,
            );
            command(&mut stage, WriterCommand::Localise);
            stage.shot(record, "No catalogue");
        },
    );
    record.scene(
        Meta {
            id: "overlay.settings",
            group: "Overlays",
            title: "Preferences",
            intent: "Personal preferences: appearance, text, motion and shortcuts.",
        },
        |record| {
            let directory = sample();
            let mut stage = stage(
                App::with_writer(open(directory.path(), "relay_hub.recite")),
                variant,
            );
            stage.act(|app| app.settings_from_menu());
            stage.shot(record, "Preferences");
        },
    );
    for (id, title, search) in [
        ("overlay.commands", "Command picker", Search::Commands),
        ("overlay.goto", "Go to beat", Search::GoTo),
        ("overlay.find", "Find in project", Search::ProjectText),
        ("overlay.passages", "Passage lookup", Search::Passages),
    ] {
        record.scene(
            Meta {
                id,
                group: "Overlays",
                title,
                intent: "Keyboard-first search over the open project, before anything is typed.",
            },
            |record| {
                let directory = sample();
                let mut stage = stage(
                    App::with_writer(open(directory.path(), "relay_hub.recite")),
                    variant,
                );
                stage.act(|app| app.open_picker(search));
                stage.shot(record, title);
            },
        );
    }
    record.scene(
        Meta {
            id: "overlay.backdrop-hatch",
            group: "Overlays",
            title: "Command picker over the hatch backdrop",
            intent: "The maintainer's comparison: the modal dim under a 45° paper hatch instead of the shipped dot screen.",
        },
        |record| {
            let directory = sample();
            let mut app = App::with_writer(open(directory.path(), "relay_hub.recite"));
            app.print_hatch();
            let mut stage = stage(app, variant);
            stage.act(|app| app.open_picker(Search::Commands));
            stage.shot(record, "Command picker, hatch backdrop");
        },
    );
    record.scene(
        Meta {
            id: "overlay.close",
            group: "Overlays",
            title: "Close with unsaved work",
            intent: "A consequential decision: wording, safe default and button weight.",
        },
        |record| {
            let directory = sample();
            let mut stage = stage(
                App::with_writer(open(directory.path(), "relay_hub.recite")),
                variant,
            );
            draft(&mut stage, "Unsaved line.");
            stage.act(|app| app.request_close());
            stage.shot(record, "Close decision");
        },
    );
}

/// The rename page as a refused rename leaves it: the beat's new id taken by another beat.
fn refuse_rename<V: WidgetView<App, Widget = Passthrough>>(stage: &mut Stage<App, V>) {
    stage.act(|app| {
        if let Some(writer) = &mut app.writer {
            let mut tools = ToolDriver::new(writer);
            writer.change_rename_name("goodbye".into());
            writer.review_project_rename();
            tools.finish(writer);
        }
    });
}

/// Settle until the pending navigation, such as a coverage run, has been accepted.
pub(super) fn navigated<V: WidgetView<App, Widget = Passthrough>>(stage: &mut Stage<App, V>) {
    for _ in 0..200 {
        if stage
            .state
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

/// Two scenes to start from and, with `fixtures`, a hub fixture that leaves and one that circles.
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
             [[scenes]]\nid = \"relay\"\nasset = \"build/relay.recitec\"\nblock = \"relay_desk\"\nparticipants = [\"mara\"]\n\
             [[scenes]]\nid = \"harbour\"\nasset = \"build/harbour.recitec\"\nblock = \"harbour\"\nparticipants = [\"mara\"]\n"
        ),
    )
    .expect("coverage manifest");
    if fixtures {
        fs::create_dir(path.join("fixtures")).expect("fixtures folder");
        fs::write(
            path.join("fixtures/leave.toml"),
            "[choices]\nrelay_desk = \"leave_desk\"\n",
        )
        .expect("leaving fixture");
        fs::write(
            path.join("fixtures/history.toml"),
            "[choices]\nrelay_desk = \"ask_station\"\nstation_history = \"ask_names\"\n",
        )
        .expect("circling fixture");
    }
}

/// What a coverage scene does after the first run.
#[derive(Clone, Copy)]
enum Coverage {
    Ran,
    Opened,
    Stale,
    Reached,
}
