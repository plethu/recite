//! Writer's views mounted in xilem's `ViewHarness` as the app shows them, with its theme and
//! fonts, and the input and lookups Writer's tests share.
use crate::presentation::Theme;
use masonry::{
    accesskit::{self, Action, Role, Toggled},
    core::{
        TextEvent, Widget, WidgetId, WidgetRef,
        keyboard::{Code, Key, KeyState, KeyboardEvent, Modifiers},
    },
    kurbo::Rect,
    peniko::Blob,
    testing::TestHarnessParams,
};
use recite_config::WriterConfig;
use recite_writer_session::typography::BUNDLED_FONTS;
use std::sync::Arc;
use xilem::WidgetView;
pub(crate) use xilem::testing::{Query, ViewHarness};

/// The function a mounted view is built from: Writer's page or one of its parts.
pub(crate) trait Logic<S: 'static>: FnMut(&mut S) -> Self::View {
    type View: WidgetView<S>;
}
impl<S: 'static, F: FnMut(&mut S) -> V, V: WidgetView<S>> Logic<S> for F {
    type View = V;
}

/// A mounted state's presentation settings, which theme its window as the app's window follows
/// its preferences: Writer's own, or the defaults for the state of a part tested alone.
pub(crate) trait Themed {
    fn presentation(&self) -> WriterConfig {
        WriterConfig::default()
    }
}
impl Themed for crate::Writer {
    fn presentation(&self) -> WriterConfig {
        self.config.writer.clone()
    }
}
impl Themed for crate::app::App {
    fn presentation(&self) -> WriterConfig {
        self.preferences.config.writer.clone()
    }
}
impl Themed for () {}
impl Themed for bool {}
impl Themed for i32 {}
impl Themed for usize {}

/// The view `logic` builds from `state`, mounted in a window of Writer's default size with the
/// theme `state`'s settings choose and the bundled fonts, so that it lays out as on screen.
pub(crate) fn mount<S: Themed + 'static, L: Logic<S>>(state: S, logic: L) -> ViewHarness<S, L> {
    mount_with(state, logic, window())
}

/// Writer's default window.
pub(crate) fn window() -> TestHarnessParams {
    TestHarnessParams::DEFAULT.with_size((1200, 900))
}

/// As [`mount`], in a window `params` sizes and scales.
pub(crate) fn mount_with<S: Themed + 'static, L: Logic<S>>(
    state: S,
    logic: L,
    params: TestHarnessParams,
) -> ViewHarness<S, L> {
    let theme = Theme::new(&state.presentation());
    let mut mounted = ViewHarness::with_params(state, logic, params);
    let harness = mounted.harness_mut();
    harness.set_default_properties(theme.properties);
    for (_, bytes) in BUNDLED_FONTS {
        harness
            .render_root()
            .register_fonts(Blob::new(Arc::new(bytes.to_vec())));
    }
    // An app delivers the actions its first layout raises, such as a resize observer's, before
    // anyone can type; left queued, they would reach the view with the first input.
    mounted.settle();
    mounted
}

/// Only nodes whose name starts with `prefix`, such as a row whose name ends with its count.
pub(crate) fn starting_with(prefix: &str) -> Query<'_> {
    Query::new().name_matching(move |name| name.starts_with(prefix))
}

/// Only the text field named `name`, not a caption of the same name.
pub(crate) fn field(name: &str) -> Query<'_> {
    Query::new()
        .name(name)
        .matching(|node| node.is_text_input())
}

/// Only the selected node `query` matches, such as a list's active row.
pub(crate) fn selected<'a>(query: impl Into<Query<'a>>) -> Query<'a> {
    query
        .into()
        .matching(|node| node.is_selected() == Some(true))
}

/// What Writer's tests do to a mounted view, each as assistive technology or a person would, and
/// each settled before it returns.
pub(crate) trait Drive {
    /// The id of the widget that built the one shown node `query` matches.
    fn id<'q>(&mut self, query: impl Into<Query<'q>>) -> WidgetId;
    /// The widget that built the one shown node `query` matches.
    fn widget<'q>(&mut self, query: impl Into<Query<'q>>) -> WidgetRef<'_, dyn Widget>;
    /// Where the widget that built the one shown node `query` matches sits in the window.
    fn bounds<'q>(&mut self, query: impl Into<Query<'q>>) -> Rect;
    /// Activate the one shown control `query` matches: a node that can be clicked, not a caption
    /// or pane of the same name.
    fn activate<'q>(&mut self, query: impl Into<Query<'q>>);
    /// The control named `name` inside the dialog named `dialog`, where a control of the same name
    /// may also sit outside it, as the preview head's does under the Configure preview slip.
    fn find_in(&mut self, dialog: &str, name: &str) -> Option<WidgetId>;
    /// Activate the control named `name` inside the dialog named `dialog`.
    fn activate_in(&mut self, dialog: &str, name: &str);
    /// Whether a shown node's name, or the text it shows or holds, includes `text`.
    fn shows_text(&mut self, text: &str) -> bool;
    /// Whether the disclosure named `name` reports itself `expanded`, or collapsed.
    fn is_expanded(&mut self, name: &str, expanded: bool) -> bool;
    /// Whether the control named `name` reports itself toggled (checked or pressed) as `on`.
    fn is_toggled(&mut self, name: &str, on: bool) -> bool;
    /// Whether the control named `name` is the selected one in its list.
    fn is_selected(&mut self, name: &str) -> bool;
    /// Step the control named `name`, such as a spin button, once up or down, as it offers.
    fn step(&mut self, name: &str, up: bool);
    /// Paste `text` into the text field named `name`.
    fn type_text(&mut self, name: &str, text: &str);
    /// Select everything in the text field named `name` and paste `text` over it.
    fn replace_text(&mut self, name: &str, text: &str);
}

impl<S: 'static, L: Logic<S>> Drive for ViewHarness<S, L> {
    #[track_caller]
    fn id<'q>(&mut self, query: impl Into<Query<'q>>) -> WidgetId {
        self.widget(query).id()
    }
    #[track_caller]
    fn widget<'q>(&mut self, query: impl Into<Query<'q>>) -> WidgetRef<'_, dyn Widget> {
        let tag = self.get(query);
        self.harness().get_widget(tag)
    }
    #[track_caller]
    fn bounds<'q>(&mut self, query: impl Into<Query<'q>>) -> Rect {
        let widget = self.widget(query);
        let ctx = widget.ctx();
        ctx.window_transform().transform_rect_bbox(ctx.border_box())
    }
    #[track_caller]
    fn activate<'q>(&mut self, query: impl Into<Query<'q>>) {
        let tag = self.get(
            query
                .into()
                .matching(|node| node.data().supports_action(Action::Click)),
        );
        self.harness_mut().accessibility_click_on(tag);
        self.settle();
    }
    #[track_caller]
    fn find_in(&mut self, dialog: &str, name: &str) -> Option<WidgetId> {
        let dialog = self.get(Query::new().name(dialog).role(Role::Dialog));
        let found = self.try_get(Query::new().name(name).within(dialog))?;
        Some(self.harness().get_widget(found).id())
    }
    #[track_caller]
    fn activate_in(&mut self, dialog: &str, name: &str) {
        let dialog = self.get(Query::new().name(dialog).role(Role::Dialog));
        self.activate(Query::new().name(name).within(dialog));
    }
    fn shows_text(&mut self, text: &str) -> bool {
        let named = Query::new().name_matching(|name| name.contains(text));
        let holding = Query::new().value_matching(|value| value.contains(text));
        !self.all(named).is_empty() || !self.all(holding).is_empty()
    }
    #[track_caller]
    fn is_expanded(&mut self, name: &str, expanded: bool) -> bool {
        self.try_get(
            Query::new()
                .name(name)
                .matching(|node| node.data().is_expanded() == Some(expanded)),
        )
        .is_some()
    }
    #[track_caller]
    fn is_toggled(&mut self, name: &str, on: bool) -> bool {
        let toggled = if on { Toggled::True } else { Toggled::False };
        self.try_get(
            Query::new()
                .name(name)
                .matching(|node| node.toggled() == Some(toggled)),
        )
        .is_some()
    }
    #[track_caller]
    fn is_selected(&mut self, name: &str) -> bool {
        self.try_get(selected(name)).is_some()
    }
    #[track_caller]
    fn step(&mut self, name: &str, up: bool) {
        let action = if up {
            Action::Increment
        } else {
            Action::Decrement
        };
        let id = self.id(Query::new()
            .name(name)
            .matching(|node| node.data().supports_action(action)));
        self.harness_mut()
            .process_access_event(accesskit::ActionRequest {
                action,
                target_tree: accesskit::TreeId::ROOT,
                target_node: id.into(),
                data: None,
            });
        self.settle();
    }
    #[track_caller]
    fn type_text(&mut self, name: &str, text: &str) {
        focus_field(self, name);
        self.harness_mut()
            .process_text_event(TextEvent::ClipboardPaste(text.into()));
        self.settle();
    }
    #[track_caller]
    fn replace_text(&mut self, name: &str, text: &str) {
        focus_field(self, name);
        let harness = self.harness_mut();
        harness.process_text_event(TextEvent::Keyboard(KeyboardEvent {
            state: KeyState::Down,
            key: Key::Character("a".into()),
            code: Code::KeyA,
            modifiers: if cfg!(target_os = "macos") {
                Modifiers::META
            } else {
                Modifiers::CONTROL
            },
            ..KeyboardEvent::default()
        }));
        harness.process_text_event(TextEvent::ClipboardPaste(text.into()));
        self.settle();
    }
}

/// Focus the text field named `name`, not a caption of the same name.
#[track_caller]
fn focus_field<S: 'static, L: Logic<S>>(mounted: &mut ViewHarness<S, L>, name: &str) {
    let field = mounted.get(field(name));
    mounted.harness_mut().focus_on(field);
}
