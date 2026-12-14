use super::*;
use crate::Phase;
use crate::Writer;
use crate::app::picker;
use crate::attention::PaneMotion;
use crate::attention::{DocumentMenu, EditingTarget, FieldRestoration};
use crate::session::Session;
use crate::tests::support::{self, mounted::Logic};
use recite_config::WriterCommand;
use std::sync::Arc;
use tokio::sync::mpsc;
use xilem::{masonry::testing::TestHarnessParams, testing::ViewHarness};
const SOURCE: &str =
    ":: start default\n> @ffee6p8\n  Original.\n> @rthh7ab\n  Afterwards.\n-> END\n";

#[path = "inline/tests.rs"]
mod inline;
#[path = "opening/tests.rs"]
mod opening;

fn mount_host(app: App) -> ViewHarness<App, impl Logic<App>> {
    ViewHarness::with_params(
        app,
        |app: &mut App| host(app, xilem::view::label("Keyboard host")),
        TestHarnessParams::DEFAULT.with_size((300, 100)),
    )
}

/// The context the native host reads from the mounted host to send its invocations.
fn context(mounted: &ViewHarness<App, impl Logic<App>>) -> Arc<Context> {
    mounted
        .root_widget()
        .get_prop::<KeyboardContext>()
        .0
        .clone()
        .expect("the host publishes its context")
}

/// Sends `action` as the native host does with `context`, and delivers it.
fn invoke(
    mounted: &mut ViewHarness<App, impl Logic<App>>,
    context: &Context,
    action: Action,
) -> usize {
    context
        .proxy
        .message(Invocation {
            action,
            generation: context.generation,
        })
        .unwrap();
    mounted.settle().delivered
}

/// What a command reaching the shell would change.
fn observed(app: &App) -> (bool, bool, Option<(Phase, DocumentMenu)>, String) {
    (
        app.picker.is_some(),
        app.settings_open(),
        app.writer
            .as_ref()
            .map(|writer| (writer.phase(), writer.document_menu())),
        app.status.clone(),
    )
}

#[test]
fn commands_reject_retired_documents_screens_analysis_and_bindings_before_and_after_rebuild() {
    for change in 0..14 {
        let writer = Writer::from_session(Session::examples().unwrap(), None);
        let mut app = App::with_writer(writer);
        if change == 5 {
            app.open_picker(picker::Search::Commands);
        }
        let mut mounted = mount_host(app);
        let retired = context(&mounted);
        let app = mounted.state_mut();
        match change {
            0 => recite_writer_app::test_support::set_welcome(&mut app.shell, true),
            1 => recite_writer_app::test_support::set_settings(&mut app.shell, true),
            2 => app.writer = Some(Writer::from_session(Session::examples().unwrap(), None)),
            3 => app
                .writer
                .as_mut()
                .unwrap()
                .session
                .edit(|model| model.refresh_project(Default::default()))
                .unwrap(),
            4 => app
                .preferences
                .config
                .writer
                .shortcuts
                .rebind(
                    WriterCommand::Save,
                    "Primary+Alt+S".to_owned().try_into().unwrap(),
                )
                .unwrap(),
            5 => app.open_picker(picker::Search::Commands),
            6 => app.writer.as_mut().unwrap().toggle_focus(),
            7 => app.preferences.config.ui.keymap = recite_config::Keymap::Vim,
            8 => app.writer.as_mut().unwrap().focus_pane(PaneMotion::Left),
            9 => recite_writer_app::test_support::set_phase(
                app.writer.as_mut().unwrap(),
                Phase::ConfirmClose,
            ),
            10 => app.writer.as_mut().unwrap().workspaces.screen = crate::workspaces::Screen::Build,
            12 => app
                .writer
                .as_mut()
                .unwrap()
                .session
                .edit(|model| model.select(recite_writer_model::View::Source))
                .unwrap(),
            13 => {
                let writer = app.writer.as_mut().unwrap();
                let target = writer
                    .session
                    .model()
                    .document()
                    .passage_snapshot()
                    .unwrap()[1]
                    .id
                    .clone();
                writer
                    .session
                    .edit(|model| model.select(recite_writer_model::View::Passage(target)))
                    .unwrap();
            }
            _ => recite_writer_app::test_support::set_document_menu(
                app.writer.as_mut().unwrap(),
                DocumentMenu::Open,
            ),
        }
        // The retired invocation reaches the host before the change rebuilds it, and again after.
        let before = observed(mounted.state());
        for _ in 0..2 {
            let close = Action::Command(WriterCommand::Close);
            assert_eq!(invoke(&mut mounted, &retired, close), 1);
            assert_eq!(observed(mounted.state()), before, "changed scope {change}");
        }
        let current = context(&mounted);
        assert_ne!(current.generation, retired.generation);
        let command = if change == 5 {
            WriterCommand::Close
        } else {
            WriterCommand::Settings
        };
        invoke(&mut mounted, &current, Action::Command(command));
        let app = mounted.state();
        if change == 5 {
            assert!(app.picker.is_none());
        } else if change == 9 {
            assert!(!app.settings_open());
            assert!(app.status.contains("Choose how to close"));
        } else {
            assert!(app.settings_open());
        }
    }
}

#[test]
fn queued_save_survives_focus_acknowledgement_and_context_refresh_without_losing_disk_work() {
    for blur in [false, true] {
        for rebuild in [false, true] {
            let directory = support::project(SOURCE).unwrap();
            let mut writer = support::open(&directory).unwrap();
            writer.change(|model| {
                model.set_draft("Accepted unsaved prose.".into());
                model.apply()
            });
            let target = EditingTarget::capture(&writer).unwrap();
            if blur {
                writer.attention.set_field(Some(target.clone()));
            } else {
                recite_writer_app::test_support::set_phase(&mut writer, Phase::ConfirmClose);
                writer.native_field_focus(Some(EditingTarget::passage(&writer, "rthh7ab".into())));
                recite_writer_app::test_support::set_phase(&mut writer, Phase::Writing);
                assert_eq!(
                    writer.field_restoration(),
                    Some(FieldRestoration::Passage(target.clone()))
                );
            }
            let mut mounted = mount_host(App::with_writer(writer));
            let (sender, mut work) = mpsc::unbounded_channel();
            mounted.state_mut().writer.as_mut().unwrap().work.sender = Some(sender);
            let acknowledged = context(&mounted);
            let generation = acknowledged.generation;
            invoke(
                &mut mounted,
                &acknowledged,
                Action::FieldFocus((!blur).then_some(target)),
            );
            assert!(
                mounted
                    .state()
                    .writer
                    .as_ref()
                    .unwrap()
                    .field_restoration()
                    .is_none()
            );
            mounted
                .state_mut()
                .writer
                .as_mut()
                .unwrap()
                .request_editing();
            if rebuild {
                mounted.settle();
                let context = context(&mounted);
                assert_eq!(context.generation, generation);
                assert_eq!(context.attention.field().is_none(), blur);
                assert_eq!(
                    context.attention.edit_request(),
                    mounted
                        .state()
                        .writer
                        .as_ref()
                        .unwrap()
                        .attention
                        .edit_request()
                );
            }
            // Saved from the context the focus was acknowledged with, delivered before the edit
            // request's rebuild unless it has already happened.
            assert_eq!(
                invoke(
                    &mut mounted,
                    &acknowledged,
                    Action::Command(WriterCommand::Save)
                ),
                1
            );
            let writer = mounted.state_mut().writer.as_mut().unwrap();
            support::finish_work(writer, &mut work).unwrap();
            assert_eq!(
                std::fs::read_to_string(directory.path().join("scene.recite")).unwrap(),
                SOURCE.replace("Original.", "Accepted unsaved prose.")
            );
            assert!(!writer.session.dirty());
        }
    }
}

#[test]
fn clearing_refused_focus_retires_its_request_without_retargeting_a_queued_save() {
    for rebuild in [false, true] {
        let directory = support::project(SOURCE).unwrap();
        let mut writer = support::open(&directory).unwrap();
        writer.change(|model| {
            model.set_draft("Accepted unsaved prose.".into());
            model.apply()?;
            model.select(recite_writer_model::View::Block("start".into()))
        });
        let runtime = Arc::new(tokio::runtime::Runtime::new().unwrap());
        let (sender, mut jobs) = mpsc::unbounded_channel();
        writer.navigation.sender = Some(sender);
        writer.navigation.runtime = Some(runtime.handle().clone());
        writer.show_workspace(crate::map::Workspace::Map);
        assert!(writer.navigation.busy());
        writer.native_field_focus(Some(EditingTarget::passage(&writer, "ffee6p8".into())));
        assert_eq!(writer.field_restoration(), Some(FieldRestoration::Clear));
        support::finish_navigation(&mut writer, &mut jobs).unwrap();
        let mut mounted = mount_host(App::with_writer(writer));
        let (sender, mut work) = mpsc::unbounded_channel();
        mounted.state_mut().writer.as_mut().unwrap().work.sender = Some(sender);
        let refused = context(&mounted);
        let generation = refused.generation;
        invoke(&mut mounted, &refused, Action::FieldFocus(None));
        assert!(
            mounted
                .state()
                .writer
                .as_ref()
                .unwrap()
                .field_restoration()
                .is_none()
        );
        if rebuild {
            mounted.settle();
            let context = context(&mounted);
            assert_eq!(context.generation, generation);
            assert!(context.field_restoration.is_none());
        }
        assert_eq!(
            invoke(&mut mounted, &refused, Action::Command(WriterCommand::Save)),
            1
        );
        let writer = mounted.state_mut().writer.as_mut().unwrap();
        support::finish_work(writer, &mut work).unwrap();
        assert_eq!(
            writer.session.model().view(),
            &recite_writer_model::View::Block("start".into())
        );
        assert!(!writer.session.model().has_draft());
        assert!(!writer.session.dirty());
        assert_eq!(
            std::fs::read_to_string(directory.path().join("scene.recite")).unwrap(),
            SOURCE.replace("Original.", "Accepted unsaved prose.")
        );
    }
}

/// Keeping a settled window in step costs the host no search of it, however long the scene; it
/// runs around every native event, many times for each key typed.
#[test]
fn settled_synchronization_does_not_search_the_window_as_the_scene_grows() {
    use crate::attention::PassageField;
    use crate::native_host::keyboard::Keyboard;
    use crate::tests::support::{
        mounted::mount,
        walks::{Walks, counted},
    };
    use std::fmt::Write as _;
    const SYNCS: usize = 10;
    for lines in [8, 400] {
        let mut source = ":: start default\n".to_owned();
        for index in 0..lines {
            let _ = write!(source, "> @line_{index:04}\n  Line {index}.\n");
        }
        source.push_str("-> END\n");
        let directory = support::project(&source).unwrap();
        let writer = support::open(&directory).unwrap();
        let editing = EditingTarget::capture(&writer).unwrap();
        let walks = Walks::default();
        let counter = walks.clone();
        let mut mounted = Box::new(mount(App::with_writer(writer), move |app: &mut App| {
            counted(super::super::view::app(app), counter.clone())
        }));
        let mut keyboard = Keyboard::default();
        for _ in 0..3 {
            keyboard.synchronize(mounted.harness_mut().render_root());
            mounted.settle();
        }
        walks.take();
        for _ in 0..SYNCS {
            keyboard.synchronize(mounted.harness_mut().render_root());
        }
        // A sync may follow the focus path down from the root once, to read the line it reaches.
        let walks = walks.take();
        assert!(
            walks <= SYNCS,
            "{lines} lines: {walks} walks in {SYNCS} syncs"
        );
        let root = mounted.harness_mut().render_root();
        let focused = root
            .focused_widget()
            .expect("focus on the line being written");
        assert_eq!(
            PassageField::focused(root.get_subwindow_root(0), focused),
            Some(editing),
            "{lines} lines"
        );
    }
}
