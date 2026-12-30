#[path = "conversion/tests.rs"]
mod conversion_flow;

use super::*;
use crate::test_support;
use recite_writer_model::OfferedChoice;
use welcome::ProjectAction;

const SOURCE: &str = ":: start default\n> @ffee6p8\n  Hello.\n-> END\n";

#[test]
fn switching_to_projects_closes_settings_and_the_workspace_menu() {
    let mut shell = Shell::empty();
    shell.set_settings_open(true);
    shell.workspace_menu = true;
    shell.show_welcome = false;
    shell.toggle_projects();
    assert!(shell.show_welcome && !shell.settings_open && !shell.workspace_menu);
    shell.toggle_projects();
    assert!(!shell.show_welcome);
}

#[test]
fn menu_actions_close_the_workspace_menu_first() {
    let mut shell = Shell::empty();
    shell.workspace_menu = true;
    shell.settings_from_menu();
    assert!(shell.settings_open && !shell.workspace_menu);
    shell.close_settings();
    assert!(!shell.settings_open);
    shell.toggle_workspace_menu();
    assert!(shell.workspace_menu);
}

#[test]
fn workspace_closes_the_settings_sheet_it_toggles() {
    let mut shell = Shell::empty();
    shell.settings_from_menu();
    shell.toggle_workspace_menu();
    assert!(!shell.settings_open && !shell.workspace_menu);
    let directory = test_support::project(SOURCE).unwrap();
    let mut shell = Shell::with_writer(test_support::open(&directory).unwrap());
    shell.settings_from_menu();
    let writer = shell.writer.as_mut().unwrap();
    assert!(
        writer.settings_sheet(),
        "the Writer knows its Workspace toggles the sheet"
    );
    writer.toggle_document_menu();
    shell.apply_writer_requests();
    let writer = shell.writer.as_ref().unwrap();
    assert!(!shell.settings_open() && !writer.settings_sheet());
    assert!(
        !writer.document_menu().is_open(),
        "closing the sheet opens no menu"
    );
}

#[test]
fn an_unavailable_project_action_says_what_it_waits_for() {
    let mut shell = Shell::empty();
    assert_eq!(
        shell.project_form_hint(),
        Some("Choose a project folder first.")
    );
    shell.edit_project_path("/typed".into());
    assert_eq!(shell.project_form_hint(), None);
    shell.choose_project_action(true);
    assert_eq!(shell.project_form_hint(), Some("Name the project first."));
    shell.edit_project_name("Saga".into());
    assert!(shell.project_form_hint().is_none() && shell.project_form_ready());
}

#[test]
fn project_form_edits_clear_a_reported_problem_and_typed_folders_replace_chosen_ones() {
    let mut shell = Shell::empty();
    shell.project_failed(ProjectAction::Open, "missing".into());
    shell.native_path = Some("/chosen".into());
    shell.edit_project_path("/typed".into());
    assert!(shell.welcome_problem.is_none() && shell.native_path.is_none());
    assert_eq!(shell.path, "/typed");
    shell.project_failed(ProjectAction::Create, "exists".into());
    shell.choose_project_action(true);
    assert!(shell.creating && shell.welcome_problem.is_none());
    shell.project_failed(ProjectAction::Create, "exists".into());
    shell.edit_project_name("Saga".into());
    assert!(shell.name == "Saga" && shell.welcome_problem.is_none());
}

#[test]
fn writer_requests_reach_the_shell_once() {
    let directory = test_support::project(SOURCE).unwrap();
    let writer = test_support::open(&directory).unwrap();
    let mut shell = Shell::with_writer(writer);
    shell.writer.as_mut().unwrap().request_settings();
    shell.apply_writer_requests();
    assert!(shell.settings_open());
    shell.close_settings();
    shell.apply_writer_requests();
    assert!(!shell.settings_open(), "a taken request does not repeat");
    shell
        .writer
        .as_mut()
        .unwrap()
        .request_search(Search::Commands);
    shell.apply_writer_requests();
    assert!(shell.picker.is_some());
    shell.writer.as_mut().unwrap().request_projects();
    shell.apply_writer_requests();
    assert!(shell.show_welcome() && !shell.settings_open());
}

#[test]
fn keep_editing_returns_from_a_close_prompt() {
    let directory = test_support::project(SOURCE).unwrap();
    let mut writer = test_support::open(&directory).unwrap();
    writer.phase = Phase::ConfirmClose;
    writer.keep_editing();
    assert_eq!(writer.phase, Phase::Writing);
}

#[test]
fn the_configure_preview_slip_is_a_modal_that_escape_dismisses() {
    use keyboard::{Action, Generations, Invocation, Modal, Scope};
    let directory = test_support::project(SOURCE).unwrap();
    let mut shell = Shell::with_writer(test_support::open(&directory).unwrap());
    let shortcuts = shell.preferences.config.writer.shortcuts.clone();
    let modal = |shell: &Shell| {
        Scope::capture(shell)
            .context(&shortcuts, Generations::default(), ())
            .modal
    };
    assert_eq!(modal(&shell), None);
    shell.writer.as_mut().unwrap().configure_trial();
    assert_eq!(modal(&shell), Some(Modal::PreviewInputs));
    let captured = Scope::capture(&shell);
    assert!(shell.invoke(
        &captured,
        &shortcuts,
        Generations::default(),
        Invocation {
            action: Action::DismissModal(Modal::PreviewInputs),
            generation: Generations::default().command,
        },
    ));
    assert!(!shell.writer.as_ref().unwrap().configuring_trial());
    assert_eq!(modal(&shell), None);
}

#[test]
fn escape_cancels_a_beat_renamed_in_place() {
    use crate::workspaces::rename::inline::{Inline, Place, Stage};
    use keyboard::{Action, Generations, Invocation, Modal, Scope};
    let directory = test_support::project(SOURCE).unwrap();
    let mut shell = Shell::with_writer(test_support::open(&directory).unwrap());
    let shortcuts = shell.preferences.config.writer.shortcuts.clone();
    let modal = |shell: &Shell| {
        Scope::capture(shell)
            .context(&shortcuts, Generations::default(), ())
            .modal
    };
    shell.writer.as_mut().unwrap().workspaces.rename.inline = Some(Inline {
        beat: "start".into(),
        name: "begin".into(),
        stage: Stage::Editing,
        place: Place::Heading,
        anchor: None,
    });
    assert_eq!(modal(&shell), Some(Modal::Rename));
    let captured = Scope::capture(&shell);
    assert!(shell.invoke(
        &captured,
        &shortcuts,
        Generations::default(),
        Invocation {
            action: Action::DismissModal(Modal::Rename),
            generation: Generations::default().command,
        },
    ));
    assert!(shell.writer.as_ref().unwrap().inline_rename().is_none());
    assert_eq!(modal(&shell), None);
}

#[test]
fn an_opened_picker_takes_the_place_of_the_label_that_opened_it() {
    use keyboard::{Action, Generations, Invocation, Scope};
    let directory = test_support::project(SOURCE).unwrap();
    let mut shell = Shell::with_writer(test_support::open(&directory).unwrap());
    let shortcuts = shell.preferences.config.writer.shortcuts.clone();
    shell.open_picker(Search::GoTo);
    assert_eq!(shell.picker.as_ref().unwrap().placement, None);
    let captured = Scope::capture(&shell);
    assert!(shell.invoke(
        &captured,
        &shortcuts,
        Generations::default(),
        Invocation {
            action: Action::PlacePicker { x: 240, y: 320 },
            generation: Generations::default().command,
        },
    ));
    assert_eq!(shell.picker.as_ref().unwrap().placement, Some((240, 320)));
}

#[test]
fn the_configure_preview_slip_hangs_where_the_host_measured_its_action() {
    use crate::trial::InputsAnchor;
    use keyboard::{Action, Generations, Invocation, Scope};
    let directory = test_support::project(SOURCE).unwrap();
    let mut shell = Shell::with_writer(test_support::open(&directory).unwrap());
    let shortcuts = shell.preferences.config.writer.shortcuts.clone();
    shell.writer.as_mut().unwrap().configure_trial();
    assert_eq!(shell.writer.as_ref().unwrap().trial.settings.anchor, None);
    let captured = Scope::capture(&shell);
    assert!(shell.invoke(
        &captured,
        &shortcuts,
        Generations::default(),
        Invocation {
            action: Action::PlaceInputsSlip(InputsAnchor {
                x: Some(135),
                head: 210,
                height: 640,
            }),
            generation: Generations::default().command,
        },
    ));
    assert_eq!(
        shell.writer.as_ref().unwrap().trial.settings.anchor,
        Some(InputsAnchor {
            x: Some(135),
            head: 210,
            height: 640,
        })
    );
    // The head is measured again while the slip is closed; the action keeps its last place.
    shell
        .writer
        .as_mut()
        .unwrap()
        .place_trial_inputs(InputsAnchor {
            x: None,
            head: 290,
            height: 640,
        });
    assert_eq!(
        shell.writer.as_ref().unwrap().trial.settings.anchor,
        Some(InputsAnchor {
            x: Some(135),
            head: 290,
            height: 640,
        })
    );
}

#[test]
fn rename_beat_from_commands_asks_which_beat_while_its_shortcut_renames_the_selected_one() {
    let directory = test_support::project(SOURCE).unwrap();
    let writer = test_support::open(&directory).unwrap();
    let mut shell = Shell::with_writer(writer);
    shell.open_picker(Search::Commands);
    shell.filter_picker("Rename beat".into());
    let index = shell
        .picker
        .as_ref()
        .unwrap()
        .matches
        .iter()
        .position(|&entry| {
            matches!(
                entry.of(&shell.picker.as_ref().unwrap().entries).item,
                picker::Item::Command(recite_config::WriterCommand::Rename)
            )
        })
        .expect("Rename beat in Commands");
    shell.activate_picker(index);
    let picker = shell.picker.as_ref().expect("the beat picker");
    assert_eq!(picker.mode(), picker::Mode::RenameBeat);
    assert!(shell.writer.as_ref().unwrap().inline_rename().is_none());
}

#[test]
fn stale_invocations_are_refused_and_current_ones_reach_their_surface() {
    use crate::attention::{DocumentMenu, PaneMotion};
    use crate::workspaces::rename::inline::{Inline, Place, Stage, Target};
    use keyboard::{Action, Generations, Invocation, Modal, Scope};
    const TWO_BEATS: &str = ":: start default\n> @ffee6p8\n  Hello.\n-> next\n\n:: next\n> @a1b2c3d\n  Again.\n-> END\n";
    let directory = test_support::project(TWO_BEATS).unwrap();
    let mut shell = Shell::with_writer(test_support::open(&directory).unwrap());
    let shortcuts = shell.preferences.config.writer.shortcuts.clone();
    let invoke = |shell: &mut Shell, action: Action| {
        let captured = Scope::capture(shell);
        shell.invoke(
            &captured,
            &shortcuts,
            Generations::default(),
            Invocation {
                action,
                generation: Generations::default().command,
            },
        )
    };

    let mut changed = shortcuts.clone();
    changed
        .rebind(
            recite_config::WriterCommand::Map,
            recite_config::WriterShortcut::default(),
        )
        .unwrap();
    let captured = Scope::capture(&shell);
    let mut stale = Generations::default();
    stale.update((&captured, &shortcuts), (&captured, &changed));
    let refused = Invocation {
        action: Action::PaneHint(true),
        generation: Generations::default().command,
    };
    assert!(!shell.invoke(&captured, &shortcuts, stale, refused));
    let refused = Invocation {
        action: Action::PaneHint(true),
        generation: Generations::default().command,
    };
    assert!(!shell.invoke(&captured, &changed, Generations::default(), refused));
    assert!(!shell.pane_hint, "a refused invocation changes nothing");

    assert!(invoke(&mut shell, Action::PaneHint(true)));
    assert!(shell.pane_hint);

    shell.writer.as_mut().unwrap().document_menu = DocumentMenu::Open;
    assert!(invoke(&mut shell, Action::DismissDocumentMenu));
    assert_eq!(
        shell.writer.as_ref().unwrap().document_menu,
        DocumentMenu::Dismissed
    );
    shell.writer.as_mut().unwrap().document_menu = DocumentMenu::Open;
    assert!(invoke(
        &mut shell,
        Action::OpenPicker {
            search: Search::GoTo,
            generation: Generations::default().picker_opening,
        }
    ));
    assert!(shell.picker.is_some());
    assert_eq!(
        shell.writer.as_ref().unwrap().document_menu,
        DocumentMenu::Closed
    );
    assert!(invoke(&mut shell, Action::SubmitPicker));

    for (forward, motion) in [(true, PaneMotion::Next), (false, PaneMotion::Previous)] {
        assert!(invoke(&mut shell, Action::CyclePane { forward }));
        let writer = shell.writer.as_ref().unwrap();
        assert_eq!(writer.attention.pane_request().unwrap().motion(), motion);
    }

    shell.picker = None;
    assert!(invoke(&mut shell, Action::StepBeat { forward: true }));
    let stepped = shell.writer.as_ref().unwrap().reading.position.as_ref();
    assert!(stepped.is_some(), "stepping selects a beat of the scene");

    shell.set_settings_open(true);
    assert!(invoke(&mut shell, Action::DismissModal(Modal::Settings)));
    assert!(!shell.settings_open);

    shell.writer.as_mut().unwrap().phase = Phase::ConfirmClose;
    assert!(invoke(
        &mut shell,
        Action::DismissModal(Modal::CloseDecision)
    ));
    assert_eq!(shell.writer.as_ref().unwrap().phase, Phase::Writing);

    shell.writer.as_mut().unwrap().workspaces.rename.inline = Some(Inline {
        beat: "start".into(),
        name: "begin".into(),
        stage: Stage::Editing,
        place: Place::Heading,
        anchor: None,
    });
    assert!(invoke(&mut shell, Action::PlaceRenameSlip { x: 12, y: 34 }));
    let inline = shell.writer.as_ref().unwrap().inline_rename().unwrap();
    assert_eq!(inline.anchor, Some((12, 34)));
    shell.writer.as_mut().unwrap().cancel_inline_rename();

    assert!(invoke(
        &mut shell,
        Action::RenameBeat(Target {
            beat: "next".into(),
            place: Place::Heading,
        })
    ));
    assert!(invoke(
        &mut shell,
        Action::ChoosePreview(OfferedChoice::new(0))
    ));
    assert!(invoke(&mut shell, Action::FieldFocus(None)));
    assert!(invoke(
        &mut shell,
        Action::Command(recite_config::WriterCommand::Settings)
    ));
    assert!(shell.settings_open);
    assert!(invoke(&mut shell, Action::SubmitProject));
}

#[test]
fn commands_follow_the_open_picker_the_welcome_screen_and_the_close_prompt() {
    use crate::attention::PaneMotion;
    use recite_config::WriterCommand;
    let directory = test_support::project(SOURCE).unwrap();
    let mut shell = Shell::with_writer(test_support::open(&directory).unwrap());

    shell.open_picker(Search::GoTo);
    shell.run_command(WriterCommand::Commands);
    assert!(shell.picker.is_some());
    shell.run_command(WriterCommand::Find);
    shell.run_command(WriterCommand::NextMatch);
    shell.run_command(WriterCommand::PreviousMatch);
    shell.run_command(WriterCommand::Save);
    assert!(shell.picker.is_some(), "other commands wait for the picker");
    shell.run_command(WriterCommand::Close);
    assert!(shell.picker.is_none());

    for (command, motion) in [
        (WriterCommand::PaneLeft, PaneMotion::Left),
        (WriterCommand::PaneRight, PaneMotion::Right),
        (WriterCommand::PaneUp, PaneMotion::Up),
        (WriterCommand::PaneDown, PaneMotion::Down),
    ] {
        shell.run_command(command);
        let writer = shell.writer.as_ref().unwrap();
        assert_eq!(writer.attention.pane_request().unwrap().motion(), motion);
    }

    shell.run_command(WriterCommand::OpenProject);
    assert!(shell.show_welcome && !shell.settings_open);
    shell.run_command(WriterCommand::Map);
    assert_eq!(shell.status, "Return to your document to run this command.");
    shell.show_welcome = false;

    shell.writer.as_mut().unwrap().phase = Phase::ConfirmClose;
    shell.run_command(WriterCommand::Map);
    assert_eq!(
        shell.status,
        "Choose how to close Writer before running another command."
    );
}

#[test]
fn a_chosen_project_folder_fills_the_path_and_a_dismissed_picker_keeps_it() {
    use opening::Output;
    let mut shell = Shell::empty();
    shell.path = "earlier".into();
    shell.auxiliary = true;
    shell.accept_project_output(Output::Chosen(None));
    assert!(!shell.auxiliary);
    assert_eq!(shell.path, "earlier");
    let folder = PathBuf::from("/projects/inn");
    shell.accept_project_output(Output::Chosen(Some(folder.clone())));
    assert_eq!(shell.path, folder.display().to_string());
    assert_eq!(shell.native_path, Some(folder));
    assert_eq!(
        format!("{:?}", Output::Chosen(None)),
        "ProjectOutput { .. }"
    );
}

#[test]
fn workspace_commands_reach_the_writer_and_need_one_to_act_on() {
    use recite_config::WriterCommand;
    let mut empty = Shell::empty();
    empty.show_welcome = false;
    empty.run_command(WriterCommand::Map);
    assert!(empty.writer.is_none() && empty.status.is_empty());

    let directory = test_support::project(SOURCE).unwrap();
    let mut shell = Shell::with_writer(test_support::open(&directory).unwrap());
    shell.show_welcome = false;
    shell.run_command(WriterCommand::Find);
    assert!(shell.picker.is_some());
    shell.picker = None;
    shell.run_command(WriterCommand::Sidebar);
    assert_eq!(shell.writer.as_ref().unwrap().status, "Scene list hidden");
    shell.run_command(WriterCommand::Focus);
    assert_eq!(shell.writer.as_ref().unwrap().status, "Writing focus");
    shell.run_command(WriterCommand::Focus);
    assert_eq!(
        shell.writer.as_ref().unwrap().status,
        "Returned to the workspace."
    );
    shell.run_command(WriterCommand::Back);
    shell.run_command(WriterCommand::Rename);
    assert!(shell.writer.as_ref().unwrap().inline_rename().is_some());
}
