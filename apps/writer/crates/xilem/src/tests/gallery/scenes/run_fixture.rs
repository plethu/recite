//! A finished preview saved as a fixture.
use super::coverage::coverage_project;
use super::in_place::prepared;
use super::*;

pub(in crate::tests::gallery) fn run_fixture(
    record: &mut Recorder,
    variant: Variant,
    settings: &Settings,
) {
    record.scene(
        &Meta {
            id: "preview.fixture-name",
            group: "Workspaces",
            title: "Preview, naming a run's fixture",
            intent: "A finished run being saved: the name field takes focus under the end of the transcript, and a name already taken is refused under it.",
        },
        |record| {
            let directory = sample();
            coverage_project(directory.path(), true);
            let mut stage = stage(
                App::with_writer(open(directory.path(), "relay_hub.recite")),
                variant,
            );
            finish_run(&mut stage);
            stage.activate("Save run as fixture");
            answered(&mut stage);
            stage.shot(record, "Naming the fixture");
            stage.act(|app| {
                if let Some(writer) = &mut app.writer {
                    writer.name_run_fixture("leave".into());
                }
            });
            stage.activate("Save fixture");
            answered(&mut stage);
            stage.shot(record, "Name taken");
        },
    );
    record.scene(
        &Meta {
            id: "preview.fixture-advice",
            group: "Workspaces",
            title: "Preview, a run that needs the project file",
            intent: "A fixture coverage won't run yet, then a run that starts at no scene: each says what the project file needs.",
        },
        |record| {
            let directory = sample();
            coverage_project(directory.path(), false);
            let mut unselected = stage(
                App::with_writer(open(directory.path(), "relay_hub.recite")),
                variant,
            );
            finish_run(&mut unselected);
            unselected.activate("Save run as fixture");
            answered(&mut unselected);
            unselected.activate("Save fixture");
            answered(&mut unselected);
            unselected.shot(record, "Saved, not selected");

            let directory = sample();
            let mut undeclared = stage(
                App::with_writer(open(directory.path(), "relay_hub.recite")),
                variant,
            );
            finish_run(&mut undeclared);
            undeclared.activate("Save run as fixture");
            answered(&mut undeclared);
            undeclared.shot(record, "No scene starts here");
        },
    );
    record.scene(
        &Meta {
            id: "flow.save-fixture",
            group: "Transitions",
            title: "Saving a run as a fixture",
            intent: "The end of a run, its fixture named, a name already taken refused, then saved.",
        },
        |record| {
            let directory = sample();
            coverage_project(directory.path(), true);
            let mut stage = stage(
                App::with_writer(open(directory.path(), "relay_hub.recite")),
                variant,
            );
            finish_run(&mut stage);
            step(&mut stage, record, settings, "Run ended");
            stage.activate("Save run as fixture");
            answered(&mut stage);
            step(&mut stage, record, settings, "Name proposed");
            stage.act(|app| {
                if let Some(writer) = &mut app.writer {
                    writer.name_run_fixture("leave".into());
                }
            });
            stage.activate("Save fixture");
            answered(&mut stage);
            step(&mut stage, record, settings, "Name taken");
            stage.act(|app| {
                if let Some(writer) = &mut app.writer {
                    writer.name_run_fixture("leaving-early".into());
                }
            });
            stage.activate("Save fixture");
            answered(&mut stage);
            step(&mut stage, record, settings, "Saved");
        },
    );
}

fn finish_run<V: WidgetView<App, Widget = Passthrough>>(stage: &mut Stage<App, V>) {
    visit(stage, &located(Screen::Preview, "relay_hub.recite"));
    stage.activate("Start preview");
    prepared(stage);
    stage.activate("Continue preview");
    stage.activate_containing("I'll leave you to it");
    for _ in 0..8 {
        let going = stage
            .state()
            .writer
            .as_ref()
            .is_some_and(Writer::trial_continues);
        if !going {
            return;
        }
        stage.activate("Continue preview");
    }
}

fn answered<V: WidgetView<App, Widget = Passthrough>>(stage: &mut Stage<App, V>) {
    for _ in 0..200 {
        if stage
            .state()
            .writer
            .as_ref()
            .is_none_or(|writer| !writer.project_jobs_busy())
        {
            return;
        }
        stage.settle();
    }
    stage
        .warnings
        .push("the project tool did not finish".into());
}
