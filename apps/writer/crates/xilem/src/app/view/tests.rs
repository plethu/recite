use super::*;
use crate::app::keyboard::ModalSurface;
use crate::native_host::keyboard::{focus::slip_anchor, tab::to_tab_stop};
use crate::tests::support::{
    self,
    mounted::{Drive, Logic, Query, ViewHarness, mount},
};
use crate::workspaces::tests::ToolDriver;
use xilem::masonry::{
    accesskit::Role,
    core::{Widget, WidgetId, WidgetRef, WindowEvent},
    widgets::{Passthrough, SizedBox},
};

/// Opens a modal over the window.
type Open = fn(&mut App);

fn page(app: &mut App) -> impl WidgetView<App, Widget = Passthrough> + use<> {
    crate::keyed::keyed((), super::app(app))
}

/// The focusable widgets inside a mounted modal surface.
fn modal_controls(widget: WidgetRef<'_, dyn Widget>, modal: bool, found: &mut Vec<WidgetId>) {
    if widget.ctx().is_stashed() {
        return;
    }
    let modal = modal
        || widget
            .downcast::<SizedBox>()
            .is_some_and(|surface| surface.get_prop::<ModalSurface>().0);
    if modal && widget.ctx().accepts_focus() {
        found.push(widget.id());
    }
    for child in widget.children() {
        modal_controls(child, modal, found);
    }
}

/// The dialog over the window and the enabled controls outside it, by name.
fn live_behind_dialog<V: Logic<App>>(
    mounted: &ViewHarness<App, V>,
) -> (Option<String>, Vec<String>) {
    let tree = mounted.harness().access_tree();
    let mut pending = vec![tree.state().root()];
    let (mut dialog, mut live) = (None, Vec::new());
    while let Some(node) = pending.pop() {
        if node.role() == Role::Dialog {
            dialog = node.label();
            continue;
        }
        if matches!(
            node.role(),
            Role::Button | Role::Tab | Role::TextInput | Role::CheckBox | Role::SpinButton
        ) && !node.is_disabled()
        {
            live.push(node.label().unwrap_or_default());
        }
        pending.extend(node.children());
    }
    (dialog, live)
}

/// The fixture's Writer at `scale`% in a 1200×800 window, with Settings open over it.
fn settings_over_writer(scale: u16) -> ViewHarness<App, impl Logic<App>> {
    let directory = support::project(recite_writer_model::FIXTURE).unwrap();
    let mut writer = support::open(&directory).unwrap();
    let mut config = writer.config.clone();
    config.writer.presentation = config
        .writer
        .presentation
        .with_value(recite_config::WriterPresentationField::UiScale, scale)
        .unwrap();
    writer.configure(config.clone());
    let mut app = App::with_writer(writer);
    app.preferences.config = config;
    app.settings_from_menu();
    let mut mounted = mount(app, page);
    mounted
        .harness_mut()
        .process_window_event(WindowEvent::Resize((1200, 800).into()));
    mounted.settle();
    mounted
}

/// Whether Settings is closed, with the document menu its toggle shares still closed.
fn settings_closed<V: Logic<App>>(mounted: &ViewHarness<App, V>) -> bool {
    let writer = mounted.state().writer.as_ref().unwrap();
    !mounted.state().settings_open()
        && !writer.settings_sheet()
        && !writer.document_menu().is_open()
}

#[test]
fn settings_is_a_modal_sheet_over_an_inert_window() {
    for scale in [100, 200] {
        let mut mounted = settings_over_writer(scale);
        let (dialog, live_behind) = live_behind_dialog(&mounted);
        assert_eq!(dialog.as_deref(), Some("Settings"));
        assert_eq!(
            live_behind,
            ["Workspace"],
            "at {scale}% only Workspace, the sheet's toggle, is live behind it"
        );
        assert!(mounted.is_expanded("Workspace", true));
        // Tab and Shift+Tab cycle through the sheet and its toggle, and reach the toggle.
        let mut inside = Vec::new();
        modal_controls(mounted.root_widget(), false, &mut inside);
        let workspace = mounted.id(Query::new().name("Workspace").role(Role::Button));
        assert!(
            inside.contains(&workspace),
            "at {scale}% Workspace is a stop"
        );
        for backwards in [false, true] {
            let mut reached = false;
            for _ in 0..2 * inside.len() + 2 {
                mounted.harness_mut().press_tab_key(backwards);
                to_tab_stop(mounted.harness_mut().render_root(), backwards);
                mounted.settle();
                // Focus brought into view can scroll a list and mount controls that weren't there
                // before, so the modal's controls are collected again after each Tab.
                inside.clear();
                modal_controls(mounted.root_widget(), false, &mut inside);
                let focused = mounted.harness().focused_widget_id();
                assert!(
                    focused.is_some_and(|id| inside.contains(&id)),
                    "at {scale}% Tab (backwards: {backwards}) left the sheet for {focused:?}"
                );
                reached |= focused == Some(workspace);
            }
            assert!(
                reached,
                "at {scale}% Tab (backwards: {backwards}) reaches Workspace"
            );
        }
    }
}

#[test]
fn workspace_closes_the_settings_sheet_it_toggles() {
    for scale in [100, 200] {
        let mut mounted = settings_over_writer(scale);
        mounted.activate("Workspace");
        assert!(
            settings_closed(&mounted),
            "at {scale}% activating Workspace closes Settings"
        );
        assert!(mounted.is_expanded("Workspace", false));
        // The sheet's layer leaves the toolbar its pointer: a press on Workspace reaches it.
        let mut mounted = settings_over_writer(scale);
        let workspace = mounted.widget(Query::new().name("Workspace").role(Role::Button));
        let centre = workspace.ctx().window_transform() * workspace.ctx().border_box().center();
        mounted.harness_mut().mouse_move(centre);
        mounted.harness_mut().mouse_button_press(None);
        mounted.harness_mut().mouse_button_release(None);
        mounted.settle();
        assert!(
            settings_closed(&mounted),
            "at {scale}% pressing Workspace closes Settings"
        );
    }
}

#[test]
fn tab_and_shift_tab_never_reach_the_tab_row_behind_a_modal() {
    let open: [(&str, Open); 3] = [
        ("command picker", |app| app.open_picker(Search::Commands)),
        ("settings", |app| app.settings_from_menu()),
        ("close decision", |app| {
            if let Some(writer) = app.writer.as_mut() {
                writer.change(|model| {
                    model.set_draft("Unsaved line.".into());
                    Ok(())
                });
            }
            app.request_close();
        }),
    ];
    for (modal, open) in open {
        let directory = support::project(recite_writer_model::FIXTURE).unwrap();
        let mut app = App::with_writer(support::open(&directory).unwrap());
        open(&mut app);
        let mut mounted = mount(app, page);
        mounted.settle();
        let mut inside = Vec::new();
        modal_controls(mounted.root_widget(), false, &mut inside);
        assert!(!inside.is_empty(), "the {modal} is mounted");
        for backwards in [false, true] {
            // Twice round the surface's stops, whichever way Tab goes.
            for _ in 0..2 * inside.len() + 2 {
                mounted.harness_mut().press_tab_key(backwards);
                to_tab_stop(mounted.harness_mut().render_root(), backwards);
                mounted.settle();
                // Focus brought into view can scroll a list and mount controls that weren't there
                // before, so the modal's controls are collected again after each Tab.
                inside.clear();
                modal_controls(mounted.root_widget(), false, &mut inside);
                let focused = mounted.harness().focused_widget_id();
                assert!(
                    focused.is_some_and(|id| inside.contains(&id)),
                    "Tab (backwards: {backwards}) left the {modal} for {focused:?}"
                );
            }
        }
    }
}

#[test]
fn the_status_bar_is_inert_behind_the_close_decision() {
    // A missing destination gives the status bar its problem count, which is a button.
    let directory = support::project(":: start default\nHello.\n-> missing\n").unwrap();
    let mut app = App::with_writer(support::open(&directory).unwrap());
    if let Some(writer) = app.writer.as_mut() {
        writer.change(|model| {
            model.set_draft("Unsaved line.".into());
            Ok(())
        });
    }
    let problems = |mounted: &ViewHarness<App, _>| {
        let tree = mounted.harness().access_tree();
        let mut pending = vec![tree.state().root()];
        let mut found = Vec::new();
        while let Some(node) = pending.pop() {
            if node
                .label()
                .is_some_and(|label| label.ends_with("problem") || label.ends_with("problems"))
                && node.role() == Role::Button
            {
                found.push(node.is_disabled());
            }
            pending.extend(node.children());
        }
        found
    };
    let mut mounted = mount(app, page);
    mounted.settle();
    assert_eq!(
        problems(&mounted),
        vec![false],
        "the count is live while writing"
    );
    mounted.state_mut().request_close();
    mounted.settle();
    assert_eq!(
        problems(&mounted),
        vec![true],
        "the count is inert behind the decision"
    );
}

#[test]
fn a_reviewed_rename_hangs_its_slip_under_the_heading_and_moves_nothing() {
    let directory = support::project(recite_writer_model::FIXTURE).unwrap();
    let app = App::with_writer(support::open(&directory).unwrap());
    let mut mounted = mount(app, page);
    mounted.settle();
    let writer = mounted.state_mut().writer.as_mut().unwrap();
    let mut tools = ToolDriver::new(writer);
    writer.rename_beat();
    writer.edit_inline_rename("renamed".into());
    writer.commit_inline_rename();
    tools.finish(writer);
    mounted.settle();
    // The native host measures the heading and hangs the slip from it.
    let heading =
        slip_anchor(mounted.harness_mut().render_root()).expect("the heading is the anchor");
    let writer = mounted.state_mut().writer.as_mut().unwrap();
    writer.place_inline_rename(heading.0, heading.1);
    mounted.settle();
    assert_eq!(
        slip_anchor(mounted.harness_mut().render_root()),
        Some(heading)
    );
    let rename = mounted.id("Rename");
    let widget = mounted.harness().get_widget_with_id(rename);
    let top = (widget.ctx().window_transform() * widget.ctx().border_box().origin()).y;
    assert!(
        top > f64::from(heading.1),
        "the slip hangs below the heading"
    );
    for action in ["Review all changes", "Cancel rename"] {
        mounted.id(action);
    }
    mounted.activate("Cancel rename");
    assert!(
        mounted
            .state()
            .writer
            .as_ref()
            .unwrap()
            .inline_rename()
            .is_none()
    );
}

#[test]
fn a_reviewed_rename_is_a_named_dialog_over_an_inert_window_that_tab_never_leaves() {
    let directory = support::project(recite_writer_model::FIXTURE).unwrap();
    let app = App::with_writer(support::open(&directory).unwrap());
    let mut mounted = mount(app, page);
    mounted.settle();
    let writer = mounted.state_mut().writer.as_mut().unwrap();
    let beat = writer.reading.selected.clone().expect("a selected beat");
    let mut tools = ToolDriver::new(writer);
    writer.rename_beat();
    writer.edit_inline_rename("renamed".into());
    writer.commit_inline_rename();
    tools.finish(writer);
    mounted.settle();
    let heading =
        slip_anchor(mounted.harness_mut().render_root()).expect("the heading is the anchor");
    let writer = mounted.state_mut().writer.as_mut().unwrap();
    writer.place_inline_rename(heading.0, heading.1);
    mounted.settle();
    // The slip is a dialog named for the beat, and the window's controls behind it, the mode
    // tabs among them, are inert.
    let (dialog, live_behind) = live_behind_dialog(&mounted);
    assert_eq!(dialog.as_deref(), Some(format!("Rename {beat}").as_str()));
    assert!(
        live_behind.iter().all(|name| name.contains("problem")),
        "only the status bar's own controls stay live: {live_behind:?}"
    );
    let mut inside = Vec::new();
    modal_controls(mounted.root_widget(), false, &mut inside);
    assert!(!inside.is_empty(), "the slip is mounted");
    for backwards in [false, true] {
        for _ in 0..2 * inside.len() + 2 {
            mounted.harness_mut().press_tab_key(backwards);
            to_tab_stop(mounted.harness_mut().render_root(), backwards);
            mounted.settle();
            let focused = mounted.harness().focused_widget_id();
            assert!(
                focused.is_some_and(|id| inside.contains(&id)),
                "Tab (backwards: {backwards}) left the rename slip for {focused:?}"
            );
        }
    }
}
