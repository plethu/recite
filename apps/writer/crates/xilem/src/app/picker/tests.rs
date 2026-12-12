#![allow(unused_imports)]
use super::*;
use crate::Phase;
use crate::Writer;
use crate::app::picker;
use crate::presentation::tokens::size::PICKER_ROWS;
use crate::session::Session;
use crate::tests::support::{
    self,
    mounted::{Drive, Logic, Query, ViewHarness, mount, mount_with, selected, starting_with},
};
use recite_config::WriterCommand;
use recite_writer_session::startup::{LaunchOptions, Startup};
use std::path::PathBuf;
use std::sync::Arc;
use tokio::sync::mpsc as async_mpsc;
use xilem::masonry::accesskit;
use xilem::masonry::testing::TestHarnessParams;
use xilem::{WidgetView, masonry::widgets::Passthrough};
#[path = "passages/tests.rs"]
mod passages;
#[path = "rename/tests.rs"]
mod rename;

#[test]
fn go_to_applies_draft_uses_the_worker_and_preserves_cross_document_selection() {
    let directory = support::project(recite_writer_model::FIXTURE).unwrap();
    std::fs::write(
        directory.path().join("other.recite"),
        ":: other default\n-> END\n",
    )
    .unwrap();
    let mut app = App::with_writer(support::open(&directory).unwrap());
    let runtime = tokio::runtime::Runtime::new().unwrap();
    let (sender, mut jobs) = async_mpsc::unbounded_channel();
    let writer = app.writer.as_mut().unwrap();
    writer.navigation.sender = Some(sender);
    writer.navigation.runtime = Some(runtime.handle().clone());
    writer.change(|model| {
        model.set_draft("Text before lookup.".into());
        Ok(())
    });
    app.open_picker(Search::GoTo);
    app.filter_picker("other".into());
    assert_eq!(app.picker.as_ref().unwrap().matches.len(), 2);
    app.step_picker(true);
    let index = app.picker.as_ref().unwrap().active;
    app.activate_picker(index);
    assert!(app.picker.is_none());
    let writer = app.writer.as_mut().unwrap();
    assert!(writer.navigation.busy());
    support::finish_navigation(writer, &mut jobs).unwrap();
    assert_eq!(
        writer.session.model().document().key().as_str(),
        "other.recite"
    );
    assert_eq!(
        writer.session.model().selected_block().unwrap().as_deref(),
        Some("other")
    );
    writer.switch(&directory.path().join("scene.recite"));
    support::finish_navigation(writer, &mut jobs).unwrap();
    assert!(!writer.session.model().has_draft());
    assert!(
        writer
            .session
            .model()
            .document()
            .source()
            .contains("Text before lookup.")
    );
}

#[test]
fn vim_alias_runs_the_shared_save_path_and_unavailable_commands_leave_search_open() {
    let directory = support::project(recite_writer_model::FIXTURE).unwrap();
    let mut app = App::with_writer(support::open(&directory).unwrap());
    app.preferences.config.ui.keymap = recite_config::Keymap::Vim;
    let (sender, mut saves) = async_mpsc::unbounded_channel();
    let writer = app.writer.as_mut().unwrap();
    writer.work.sender = Some(sender);
    writer.change(|model| {
        model.set_draft("Save from command search.".into());
        Ok(())
    });
    app.open_picker(Search::Commands);
    app.filter_picker("Forward".into());
    app.activate_picker(0);
    assert!(app.picker.is_some());
    app.filter_picker(":w".into());
    assert_eq!(app.picker.as_ref().unwrap().matches.len(), 1);
    app.activate_picker(0);
    assert!(app.picker.is_none());
    let writer = app.writer.as_mut().unwrap();
    assert!(writer.work.busy());
    support::finish_work(writer, &mut saves).unwrap();
    assert!(
        std::fs::read_to_string(directory.path().join("scene.recite"))
            .unwrap()
            .contains("Save from command search.")
    );
}

#[test]
fn localisation_command_opens_the_native_workspace_without_applying_manuscript_typing() {
    let directory = support::project(recite_writer_model::FIXTURE).unwrap();
    let mut app = App::with_writer(support::open(&directory).unwrap());
    app.writer.as_mut().unwrap().change(|model| {
        model.set_draft("Keep this pending manuscript.".into());
        Ok(())
    });
    app.open_picker(Search::Commands);
    app.filter_picker("Localise".into());
    app.activate_picker(0);
    assert!(app.picker.is_none());
    let writer = app.writer.as_ref().unwrap();
    assert!(matches!(
        writer.workspaces.screen,
        crate::workspaces::Screen::Localisation
    ));
    assert_eq!(
        writer.session.model().draft(),
        "Keep this pending manuscript."
    );
    assert!(writer.session.model().has_draft());
}

#[test]
fn saved_text_search_excludes_field_drafts_and_empty_search_has_no_results() {
    let directory = support::project(recite_writer_model::FIXTURE).unwrap();
    let mut app = App::with_writer(support::open(&directory).unwrap());
    let original = app
        .writer
        .as_ref()
        .unwrap()
        .session
        .model()
        .draft()
        .to_owned();
    app.writer.as_mut().unwrap().change(|model| {
        model.set_draft("Unsearchable field draft.".into());
        Ok(())
    });
    app.open_picker(Search::ProjectText);
    assert_eq!(app.picker.as_ref().unwrap().total, 0);
    app.filter_picker("Unsearchable".into());
    assert_eq!(app.picker.as_ref().unwrap().total, 0);
    app.filter_picker(original.split_whitespace().next().unwrap().into());
    assert!(app.picker.as_ref().unwrap().total > 0);
    app.dismiss_picker();
    assert_eq!(
        app.writer.as_ref().unwrap().session.model().draft(),
        "Unsearchable field draft."
    );
}

#[test]
fn cancelled_lookup_preserves_the_accepted_query_and_new_writer_has_no_repeat_cursor() {
    let directory = support::project(recite_writer_model::FIXTURE).unwrap();
    std::fs::write(
        directory.path().join("other.recite"),
        ":: other default\n-> END\n",
    )
    .unwrap();
    let mut app = App::with_writer(support::open(&directory).unwrap());
    let runtime = tokio::runtime::Runtime::new().unwrap();
    let (sender, mut jobs) = async_mpsc::unbounded_channel();
    let writer = app.writer.as_mut().unwrap();
    writer.navigation.sender = Some(sender);
    writer.navigation.runtime = Some(runtime.handle().clone());
    app.open_picker(Search::GoTo);
    app.filter_picker("other".into());
    app.activate_picker(1);
    support::finish_navigation(app.writer.as_mut().unwrap(), &mut jobs).unwrap();
    app.open_picker(Search::GoTo);
    app.filter_picker("missing".into());
    app.dismiss_picker();
    app.run_command(WriterCommand::NextMatch);
    support::finish_navigation(app.writer.as_mut().unwrap(), &mut jobs).unwrap();
    assert_eq!(
        app.writer
            .as_ref()
            .unwrap()
            .session
            .model()
            .document()
            .key()
            .as_str(),
        "other.recite"
    );
    app.writer = Some(Writer::from_session(Session::examples().unwrap(), None));
    app.run_command(WriterCommand::NextMatch);
    let writer = app.writer.as_ref().unwrap();
    assert!(!writer.navigation.busy());
    assert!(writer.status.contains("before repeating"));
}

#[test]
fn native_picker_renders_bounded_results_at_personal_scales() {
    for scale in [100, 200] {
        let writer = Writer::from_session(Session::examples().unwrap(), None);
        let mut app = App::with_writer(writer);
        app.preferences.config.writer.presentation = app
            .preferences
            .config
            .writer
            .presentation
            .with_value(recite_config::WriterPresentationField::UiScale, scale)
            .unwrap();
        app.theme.refresh(&app.shell.preferences.config.writer);
        let mut mounted = mount_with(app, page, TestHarnessParams::DEFAULT.with_size((1280, 800)));
        for mode in [Mode::Commands, Mode::GoTo, Mode::Destinations] {
            let app = mounted.state_mut();
            if mode == Mode::Destinations {
                let writer = app.writer.as_mut().unwrap();
                let beat = writer.session.model().selected_block().unwrap().unwrap();
                writer.choose_destination(recite_writer_model::RouteOwner::Beat(beat));
                app.open_editor_choices();
            } else {
                app.open_picker(if mode == Mode::Commands {
                    Search::Commands
                } else {
                    Search::GoTo
                });
            }
            mounted.settle();
            let tree = mounted.harness().access_tree();
            let mut pending = vec![tree.state().root()];
            let mut query = false;
            while let Some(node) = pending.pop() {
                query |= node.label().as_deref() == Some("Search query");
                pending.extend(node.children());
            }
            assert!(query);
            let lines = mounted_results(&mut mounted);
            assert!(
                (1..=MOUNTED_RESULTS).contains(&lines),
                "{mode:?} at {scale}%: {lines} result lines mounted"
            );
            if let Ok(prefix) = std::env::var("RECITE_CAPTURE_PICKER") {
                mounted
                    .harness_mut()
                    .render()
                    .save(format!("{prefix}-{mode:?}-{scale}.png"))
                    .unwrap();
            }
        }
    }
}

/// The most result lines a picker's list mounts however many matches it has: those in view and
/// its virtual scroll's overscan, a view's worth before them and two after.
const MOUNTED_RESULTS: usize = 4 * PICKER_ROWS;

/// How many result lines the picker's list has mounted.
fn mounted_results(mounted: &mut ViewHarness<App, impl Logic<App>>) -> usize {
    let results = mounted.get("Results");
    let id = mounted.harness().get_widget(results).id();
    support::access_node(mounted.harness(), id).map_or(0, |list| list.children().count())
}

fn page(app: &mut App) -> impl WidgetView<App, Widget = Passthrough> + use<> {
    crate::keyed::keyed((), super::super::view::app(app))
}

#[test]
fn a_choice_slip_opens_on_the_current_value_and_marks_its_label_expanded() {
    let mut writer = Writer::from_session(Session::examples().unwrap(), None);
    writer
        .follow_location(&recite_writer_session::location::Location {
            document: "relay_hub.recite".into(),
            ..Default::default()
        })
        .unwrap();
    writer.change(|model| model.select(recite_writer_model::View::Passage("desk_greeting".into())));
    let mut mounted = mount(App::with_writer(writer), page);
    let open = |mounted: &mut ViewHarness<App, _>, name: &str| {
        assert!(mounted.is_expanded(name, false), "{name}");
        mounted.activate(name);
        mounted.state_mut().open_editor_choices();
        mounted.settle();
        assert!(mounted.is_expanded(name, true), "{name}");
        let picker = mounted.state().picker.as_ref().unwrap();
        (
            picker.entries[picker.matches[picker.active]].title.clone(),
            picker.one_kind(),
        )
    };
    let speaker = "Change speaker, Mara…";
    // Speakers are listed by name, each with the id the script stores beside it.
    assert_eq!(open(&mut mounted, speaker), ("Mara".into(), false));
    // A row's name says both, so a listener hears the id the script stores.
    mounted.id("Ivo Marsh, ivo");
    assert_eq!(Mode::Speakers.placeholder(), "Find speaker");
    mounted.state_mut().dismiss_picker();
    mounted.settle();
    assert!(mounted.is_expanded(speaker, false));
    mounted
        .state_mut()
        .writer
        .as_mut()
        .unwrap()
        .change(|model| model.select(recite_writer_model::View::Passage("ask_station".into())));
    mounted.settle();
    // The end of the conversation is not a beat, so destinations keep their kinds.
    assert_eq!(
        open(&mut mounted, "Change destination, station_history…"),
        ("station_history".into(), false)
    );
    let index = mounted.state().picker.as_ref().unwrap().active;
    mounted.state_mut().activate_picker(index);
    mounted.settle();
    assert!(mounted.is_expanded("Change destination, station_history…", false));
}

#[test]
fn a_selected_result_is_underscored_just_under_its_words() {
    use masonry::core::WidgetRef;
    use masonry::widgets::Label;
    let mut writer = Writer::from_session(Session::examples().unwrap(), None);
    writer
        .follow_location(&recite_writer_session::location::Location {
            document: "relay_hub.recite".into(),
            ..Default::default()
        })
        .unwrap();
    let app = App::with_writer(writer);
    let mut mounted = mount(app, page);
    mounted.state_mut().open_picker(picker::Search::Passages);
    mounted.state_mut().filter_picker("smoke".into());
    mounted.settle();
    // The underscore is drawn at the bottom of the decoration around the title, so that box ends
    // where the title's words do, not where the row's height does.
    fn bottom(widget: WidgetRef<'_, dyn masonry::core::Widget>) -> f64 {
        widget
            .ctx()
            .window_transform()
            .transform_rect_bbox(widget.ctx().border_box())
            .y1
    }
    let mut found = Vec::new();
    // The innermost decoration inside a result's button, where each row's title sits.
    let mut pending = vec![(mounted.root_widget(), None)];
    while let Some((widget, decoration)) = pending.pop() {
        let decoration = match widget.short_type_name() {
            "Button" => Some(None),
            name if name.starts_with("Decor") => decoration.map(|_| Some(bottom(widget))),
            _ => decoration,
        };
        if let Some(Some(decoration)) = decoration
            && widget.short_type_name() == "ShapedText"
            && widget.downcast::<Label>().is_none()
        {
            found.push((decoration, bottom(widget)));
        }
        pending.extend(
            widget
                .children()
                .into_iter()
                .map(|child| (child, decoration)),
        );
    }
    assert_ne!(found, []);
    for (decoration, words) in found {
        assert!(
            approx::abs_diff_eq!(decoration, words, epsilon = 1.),
            "{decoration} {words}"
        );
    }
}
