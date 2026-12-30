//! At 200% in a 1200×800 window every overlay stays inside the window; its content reflows or
//! scrolls within it.
use super::*;
use crate::Writer;
use crate::app::picker::Search;
use crate::attention::{Pane, Region};
use crate::native_host::keyboard::Keyboard;
use crate::native_host::keyboard::focus::slip_anchor;
use crate::presentation::{space, tokens::size};
use crate::workspaces::tests::ToolDriver;
use xilem::masonry::core::{Widget, WidgetId, WidgetRef};
use xilem::masonry::kurbo::Vec2;
use xilem::masonry::theme;
use xilem::masonry::widgets::{Button, Flex};

/// Opens one overlay over the window.
type Open = fn(&mut App);

fn writer_of(mounted: &mut ViewHarness<App, impl Logic<App>>) -> &mut Writer {
    mounted.state_mut().writer.as_mut().unwrap()
}

fn dialogs(mounted: &ViewHarness<App, impl Logic<App>>) -> Vec<(String, Rect)> {
    nodes(mounted, Role::Dialog)
}

/// The fixture project in a 1200×800 window at `scale` percent, with the folder it lives in.
/// Boxed, since the harness is large enough that copies of it in a debug test frame overflow
/// the default test stack.
fn window(scale: u16) -> (tempfile::TempDir, Box<ViewHarness<App, impl Logic<App>>>) {
    window_with_source(scale, recite_writer_model::FIXTURE)
}

fn window_with_source(
    scale: u16,
    source: &str,
) -> (tempfile::TempDir, Box<ViewHarness<App, impl Logic<App>>>) {
    let directory = support::project(source).unwrap();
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
    let mut mounted = Box::new(mount(app, page));
    mounted
        .harness_mut()
        .process_window_event(WindowEvent::Resize((1200, 800).into()));
    mounted.settle();
    (directory, mounted)
}

/// The bounds of every accessibility node with `role`, by label.
fn nodes(mounted: &ViewHarness<App, impl Logic<App>>, role: Role) -> Vec<(String, Rect)> {
    let tree = mounted.harness().access_tree();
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
        // The slip covers the head, so a listener hears the open slip, not the button under it.
        let slip = Query::new().name("Configure preview").role(Role::Dialog);
        assert!(mounted.try_get(slip).is_some(), "{scale}%");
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
            let start = mounted.id("Start preview");
            let target = mounted.harness_mut().make_dyn_tag_for_widget(start);
            mounted.harness_mut().mouse_click_on(target, None);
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

#[test]
fn preview_inputs_hug_their_fields_and_scroll_at_the_minimum_window_size() {
    let source = ":: preview\n> @values\n  {alice} {bob} {clara} {dan}\n-> END\n";
    let (_directory, mut mounted) = window_with_source(200, source);
    writer_of(&mut mounted).trial.visible = true;
    writer_of(&mut mounted).configure_trial();

    mounted
        .harness_mut()
        .process_window_event(WindowEvent::Resize((1200, 1600).into()));
    mounted.settle();
    let viewport = mounted.id("Preview inputs");
    let last_field = mounted.id("Preview value: dan");
    let view = support::access_node(mounted.harness(), viewport).unwrap();
    let last = support::access_node(mounted.harness(), last_field).unwrap();
    assert!(view.data().scroll_y_max().is_none());
    let view_bottom = view.bounding_box().unwrap().y1;
    let last_bottom = last.bounding_box().unwrap().y1;
    assert!(
        (0. ..=space::GROUPS).contains(&(view_bottom - last_bottom)),
        "{last_bottom} vs {view_bottom}"
    );

    mounted
        .harness_mut()
        .process_window_event(WindowEvent::Resize((900, 650).into()));
    mounted.settle();
    let close = "Done with preview inputs";
    let close_before = mounted.widget(close).ctx().window_transform();
    let (range, bounds) = {
        let node = support::access_node(mounted.harness(), viewport).unwrap();
        assert!(node.data().scroll_x_max().is_none());
        (
            node.data().scroll_y_max().unwrap(),
            node.bounding_box().unwrap(),
        )
    };
    assert!(range > 0.);
    mounted
        .harness_mut()
        .mouse_move(Rect::new(bounds.x0, bounds.y0, bounds.x1, bounds.y1).center());
    mounted
        .harness_mut()
        .mouse_wheel(Vec2::new(0., -2. * range));
    mounted.settle();
    let node = support::access_node(mounted.harness(), viewport).unwrap();
    assert_eq!(node.data().scroll_y(), Some(range));
    let last = support::access_node(mounted.harness(), last_field).unwrap();
    let last_bounds = last.bounding_box().unwrap();
    assert!(last_bounds.y0 >= bounds.y0 && last_bounds.y1 <= bounds.y1);
    assert_eq!(mounted.widget(close).ctx().window_transform(), close_before);
}

/// The widget a pane's `Region` marks.
fn region(mounted: &ViewHarness<App, impl Logic<App>>, pane: Pane) -> WidgetRef<'_, dyn Widget> {
    let mut pending = vec![mounted.root_widget()];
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
                && support::access_node(mounted.harness(), widget.id())
                    .is_some_and(|node| node.label().as_deref() == Some("Configure preview"))
            {
                found = Some(widget.id());
            }
            pending.extend(widget.children());
        }
        found.expect("the menu's Configure preview")
    };
    mounted.harness_mut().render_root().focus_on(Some(item));
    let target = mounted.harness_mut().make_dyn_tag_for_widget(item);
    mounted.harness_mut().mouse_click_on(target, None);
    mounted.settle();
    assert!(writer_of(&mut mounted).configuring_trial());
    // The host sees the slip open, then close, as it would across two frames.
    host.synchronize(mounted.harness_mut().render_root());
    writer_of(&mut mounted).close_trial_inputs();
    mounted.settle();
    host.synchronize(mounted.harness_mut().render_root());
    let focused = mounted
        .harness()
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
        open(mounted.state_mut());
        mounted.settle();
        if overlay == "rename slip" {
            // The native host measures the heading and hangs the slip from it.
            let heading =
                slip_anchor(mounted.harness_mut().render_root()).expect("a heading to hang from");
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
