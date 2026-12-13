use super::*;
use crate::{map::Workspace, workspaces::Screen};
use recite_writer_model::{View as DocumentView, Workbench};

/// Go To, opened as the native host opens it with `context`.
fn go_to(context: &Context) -> Action {
    Action::OpenPicker {
        search: picker::Search::GoTo,
        generation: context.picker_opening_generation,
    }
}

#[test]
fn queued_picker_opening_survives_real_save_reconciliation_before_and_after_rebuild() {
    for rebuild in [false, true] {
        let directory = support::project(SOURCE).unwrap();
        let mut writer = support::open(&directory).unwrap();
        writer.change(|model| {
            model.set_draft("Current text after Save.".into());
            Ok(())
        });
        let (sender, mut work) = mpsc::unbounded_channel();
        writer.work.sender = Some(sender);
        writer.save();
        let mut mounted = mount_host(App::with_writer(writer));
        let captured = Scope::capture(mounted.state());
        let opening = context(&mounted);
        support::finish_work(mounted.state_mut().writer.as_mut().unwrap(), &mut work).unwrap();
        assert!(
            std::fs::read_to_string(directory.path().join("scene.recite"))
                .unwrap()
                .contains("Current text after Save.")
        );
        let current = Scope::capture(mounted.state());
        assert!(!captured.same_command_scope(&current));
        assert!(captured.same_picker_opening_scope(&current));
        if rebuild {
            mounted.settle();
            assert_ne!(context(&mounted).generation, opening.generation);
        }
        assert_eq!(invoke(&mut mounted, &opening, go_to(&opening)), 1);
        let app = mounted.state();
        assert_eq!(app.picker.as_ref().unwrap().mode(), picker::Mode::GoTo);
    }
}

#[test]
fn picker_opening_still_rejects_changed_lifetime_document_selection_screen_picker_and_bindings() {
    for change in 0..13 {
        let directory = support::project(SOURCE).unwrap();
        let mut writer = support::open(&directory).unwrap();
        if change == 1 {
            writer.change(|model| model.select(DocumentView::Source));
        }
        // An accepted opening closes the document menu, so a retired one shows even where the
        // picker itself would refuse to open.
        recite_writer_app::test_support::set_document_menu(&mut writer, DocumentMenu::Open);
        let mut app = App::with_writer(writer);
        if matches!(change, 10 | 11) {
            app.open_picker(picker::Search::Commands);
        }
        let mut mounted = mount_host(app);
        let retired = context(&mounted);
        let app = mounted.state_mut();
        match change {
            0 => app.writer.as_mut().unwrap().window = recite_writer_app::WindowKey::next(),
            1 => app.writer.as_mut().unwrap().change(|model| {
                *model = Workbench::open("other.recite", SOURCE)?;
                model.select(DocumentView::Source)
            }),
            2 => app
                .writer
                .as_mut()
                .unwrap()
                .change(|model| model.select(DocumentView::Passage("rthh7ab".into()))),
            3 => app.writer.as_mut().unwrap().workspaces.screen = Screen::Build,
            4 => app.open_picker(picker::Search::Commands),
            5 => {
                app.preferences
                    .config
                    .writer
                    .shortcuts
                    .rebind(
                        WriterCommand::GoTo,
                        "Primary+Alt+P".to_owned().try_into().unwrap(),
                    )
                    .unwrap();
            }
            6 => app.writer.as_mut().unwrap().map.workspace = Workspace::Map,
            7 => recite_writer_app::test_support::set_settings(&mut app.shell, true),
            8 => recite_writer_app::test_support::set_welcome(&mut app.shell, true),
            9 => recite_writer_app::test_support::set_phase(
                app.writer.as_mut().unwrap(),
                Phase::ConfirmClose,
            ),
            10 => app.open_picker(picker::Search::Commands),
            11 => app.step_picker(true),
            _ => app.preferences.config.ui.keymap = recite_config::Keymap::Vim,
        }
        // Delivered before the change rebuilds the host, and again after.
        let shown = |app: &App| {
            (
                observed(app),
                app.picker.as_ref().map(|picker| picker.mode()),
            )
        };
        let before = shown(mounted.state());
        for _ in 0..2 {
            assert_eq!(invoke(&mut mounted, &retired, go_to(&retired)), 1);
            assert_eq!(shown(mounted.state()), before, "changed scope {change}");
        }
    }
}

#[test]
fn accepted_opening_closes_the_document_menu_before_presenting_search() {
    let mut writer = Writer::from_session(Session::examples().unwrap(), None);
    recite_writer_app::test_support::set_document_menu(&mut writer, DocumentMenu::Open);
    let mut mounted = mount_host(App::with_writer(writer));
    let opening = context(&mounted);
    assert_eq!(invoke(&mut mounted, &opening, go_to(&opening)), 1);
    let app = mounted.state_mut();
    assert!(app.picker.is_some());
    app.dismiss_picker();
    assert_eq!(
        app.writer.as_ref().unwrap().document_menu(),
        DocumentMenu::Closed
    );
}
