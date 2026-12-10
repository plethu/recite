//! At 200% in a 1200×800 window every overlay stays inside the window; its content reflows or
//! scrolls within it.
use super::*;
use crate::Writer;
use crate::app::picker::Search;
use crate::attention::{Pane, Region};
use crate::native_host::keyboard::Keyboard;
use crate::native_host::keyboard::focus::slip_anchor;
use crate::presentation::tokens::size;
use crate::workspaces::tests::ToolDriver;
use xilem::masonry::core::{Widget, WidgetId, WidgetRef};
use xilem::masonry::theme;
use xilem::masonry::widgets::{Button, Flex};

/// Opens one overlay over the window.
type Open = fn(&mut App);

fn writer_of(
    mounted: &mut Mounted<App, impl WidgetView<App, Widget = Passthrough>>,
) -> &mut Writer {
    mounted.state.writer.as_mut().unwrap()
}

fn dialogs(
    mounted: &Mounted<App, impl WidgetView<App, Widget = Passthrough>>,
) -> Vec<(String, Rect)> {
    nodes(mounted, Role::Dialog)
}

/// The fixture project in a 1200×800 window at `scale` percent, with the folder it lives in.
/// Boxed, since the harness is large enough that copies of it in a debug test frame overflow
/// the default test stack.
fn window(
    scale: u16,
) -> (
    tempfile::TempDir,
    Box<Mounted<App, impl WidgetView<App, Widget = Passthrough>>>,
) {
    let directory = support::project(recite_writer_model::FIXTURE).unwrap();
    let mut writer = support::open(&directory).unwrap();
    let mut config = writer.config.clone();
    config.writer.presentation = config
        .writer
        .presentation
        .with_value(WriterPresentationField::UiScale, scale)
        .unwrap();
    writer.configure(config.clone());
    let mut app = App::with_writer(writer);
    app.preferences.config = config;
    app.theme.refresh(&app.shell.preferences.config.writer);
    let properties = app.theme.properties.clone();
    let mut mounted = Box::new(Mounted::new(app, page));
    mounted.harness.set_default_properties(properties);
    mounted
        .harness
        .process_window_event(WindowEvent::Resize((1200, 800).into()));
    mounted.settle();
    (directory, mounted)
}

/// The bounds of every accessibility node with `role`, by label.
fn nodes(
    mounted: &Mounted<App, impl WidgetView<App, Widget = Passthrough>>,
    role: Role,
) -> Vec<(String, Rect)> {
    let tree = mounted.harness.access_tree();
    let mut pending = vec![tree.state().root()];
    let mut found = Vec::new();
    while let Some(node) = pending.pop() {
        if node.role() == role
            && let Some(bounds) = node.bounding_box()
        {
            let bounds = Rect::new(bounds.x0, bounds.y0, bounds.x1, bounds.y1);
            found.push((node.label().unwrap_or_default(), bounds));
        }
        pending.extend(node.children());
    }
    found
}

#[test]
fn the_configure_slip_keeps_its_fields_clear_of_its_scrollbar_and_says_it_is_open() {
    let scrollbar = theme::SCROLLBAR_WIDTH + 2. * theme::SCROLLBAR_PAD;
    let ring = size::FOCUS_OUTLINE + 3.;
    for scale in [100, 200] {
        let (_directory, mut mounted) = window(scale);
        writer_of(&mut mounted).trial.visible = true;
        mounted.settle();
        assert!(mounted.is_expanded("Configure preview", false), "{scale}%");
        writer_of(&mut mounted).configure_trial();
        mounted.settle();
        assert!(mounted.is_expanded("Configure preview", true), "{scale}%");
        let pane = nodes(&mounted, Role::ScrollView)
            .into_iter()
            .find(|(name, _)| name == "Preview inputs")
            .expect("the slip's scrolling fields")
            .1;
        let fields: Vec<_> = nodes(&mounted, Role::TextInput)
            .into_iter()
            .filter(|(_, bounds)| bounds.x0 >= pane.x0 && bounds.x1 <= pane.x1)
            .collect();
        assert!(!fields.is_empty(), "{scale}%: the slip has fields");
        for (name, bounds) in fields {
            // A focused field's ring stays left of the overlay scrollbar at the pane's right edge.
            assert!(
                bounds.x1 + ring <= pane.x1 - scrollbar,
                "{scale}%: {name} {bounds:?} runs under the scrollbar of {pane:?}"
            );
        }
        if scale == 100 {
            // The slip hangs under the head, and its placement leaves the head's actions to the
            // pointer: Start preview takes a press with the slip open.
            let before = writer_of(&mut mounted).trial.status.clone();
            let start = mounted.find("Start preview");
            let target = mounted.harness.make_dyn_tag_for_widget(start);
            mounted.harness.mouse_click_on(target, None);
            mounted.settle();
            assert_ne!(
                writer_of(&mut mounted).trial.status,
                before,
                "the press started a run"
            );
        }
        writer_of(&mut mounted).close_trial_inputs();
        mounted.settle();
        assert!(mounted.is_expanded("Configure preview", false), "{scale}%");
    }
}

/// The widget a pane's `Region` marks.
fn region(
    mounted: &Mounted<App, impl WidgetView<App, Widget = Passthrough>>,
    pane: Pane,
) -> WidgetRef<'_, dyn Widget> {
    let mut pending = vec![mounted.harness.root_widget().as_dyn()];
    while let Some(widget) = pending.pop() {
        let marked = widget
            .downcast::<SizedBox>()
            .map(|area| area.get_prop::<Region>().0)
            .or_else(|| {
                widget
                    .downcast::<Flex>()
                    .map(|area| area.get_prop::<Region>().0)
            });
        if marked == Some(Some(pane)) && !widget.ctx().is_stashed() {
            return widget;
        }
        pending.extend(widget.children());
    }
    panic!("no {pane:?} pane");
}
/// Whether `id` lies in `widget`'s subtree.
fn holds(widget: WidgetRef<'_, dyn Widget>, id: WidgetId) -> bool {
    widget.id() == id || widget.children().into_iter().any(|child| holds(child, id))
}

#[test]
fn preview_inputs_opened_from_the_workspace_menu_return_focus_to_the_preview() {
    let (_directory, mut mounted) = window(100);
    let mut host = Keyboard::default();
    writer_of(&mut mounted).trial.visible = true;
    writer_of(&mut mounted).toggle_document_menu();
    mounted.settle();
    // The menu's own item, not Configure… in the preview's head, which shares its name.
    let item = {
        let menu = region(&mounted, Pane::DocumentActions);
        let mut pending = vec![menu];
        let mut found = None;
        while let Some(widget) = pending.pop() {
            if widget.downcast::<Button>().is_some()
                && support::access_node(&mounted.harness, widget.id())
                    .is_some_and(|node| node.label().as_deref() == Some("Configure preview"))
            {
                found = Some(widget.id());
            }
            pending.extend(widget.children());
        }
        found.expect("the menu's Configure preview")
    };
    mounted.harness.render_root().focus_on(Some(item));
    let target = mounted.harness.make_dyn_tag_for_widget(item);
    mounted.harness.mouse_click_on(target, None);
    mounted.settle();
    assert!(writer_of(&mut mounted).configuring_trial());
    // The host sees the slip open, then close, as it would across two frames.
    host.synchronize(mounted.harness.render_root());
    writer_of(&mut mounted).close_trial_inputs();
    mounted.settle();
    host.synchronize(mounted.harness.render_root());
    let focused = mounted
        .harness
        .focused_widget_id()
        .expect("focus after closing");
    let preview = region(&mounted, Pane::Preview);
    assert!(
        holds(preview, focused),
        "focus returned to {focused:?}, outside the preview"
    );
}

#[test]
fn no_overlay_runs_past_a_1200_by_800_window_at_200_percent() {
    let overlays: [(&str, Open); 7] = [
        ("Settings", |app| app.settings_from_menu()),
        ("Commands", |app| app.open_picker(Search::Commands)),
        ("find", |app| app.open_picker(Search::ProjectText)),
        ("go to", |app| app.open_picker(Search::GoTo)),
        ("close decision", |app| {
            let writer = app.writer.as_mut().unwrap();
            writer.change(|model| {
                model.set_draft("Unsaved line.".into());
                Ok(())
            });
            app.request_close();
        }),
        ("rename slip", |app| {
            let writer = app.writer.as_mut().unwrap();
            let mut tools = ToolDriver::new(writer);
            writer.rename_beat();
            writer.edit_inline_rename("renamed".into());
            writer.commit_inline_rename();
            tools.finish(writer);
        }),
        ("configure slip", |app| {
            let writer = app.writer.as_mut().unwrap();
            writer.trial.visible = true;
            writer.configure_trial();
        }),
    ];
    for (overlay, open) in overlays {
        let (_directory, mut mounted) = window(200);
        open(&mut mounted.state);
        mounted.settle();
        if overlay == "rename slip" {
            // The native host measures the heading and hangs the slip from it.
            let heading =
                slip_anchor(mounted.harness.render_root()).expect("a heading to hang from");
            writer_of(&mut mounted).place_inline_rename(heading.0, heading.1);
            mounted.settle();
        }
        let found = dialogs(&mounted);
        assert!(!found.is_empty(), "the {overlay} is a dialog");
        for (name, bounds) in found {
            assert!(
                bounds.x0 >= 0. && bounds.x1 <= 1200. && bounds.y0 >= 0. && bounds.y1 <= 800.,
                "the {overlay} ({name}) runs past the window: {bounds:?}"
            );
        }
    }
}
