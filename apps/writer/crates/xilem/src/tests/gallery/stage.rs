//! A real Xilem view loop with live workers, the Writer's own theme and fonts, and a rendered frame.
use super::record::Recorder;
use crate::native_host::keyboard::Keyboard;
use crate::native_host::keyboard::{focus::slip_anchor, tab::to_tab_stop};
use crate::presentation::tokens::size;
use masonry::testing::{TestHarness, TestHarnessParams};
use std::sync::Arc;
use std::time::Duration;
use xilem::WidgetView;
use xilem::masonry::{
    accesskit::{Action, ActionRequest, TreeId},
    core::{DefaultProperties, PointerButton, WidgetId},
    peniko::{Blob, Color},
    widgets::Passthrough,
};
use xilem::testing::{Query, ViewHarness};

/// The default properties and canvas colour a state's window would use right now.
pub(crate) struct Look {
    pub properties: Arc<DefaultProperties>,
    pub canvas: Color,
}

/// A logical window size and the device scale it is rasterised at.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Frame {
    pub width: u32,
    pub height: u32,
    pub scale: f64,
}
impl Frame {
    pub const DEFAULT: Self = Self {
        width: 1200,
        height: 800,
        scale: 1.,
    };
    pub const MINIMUM: Self = Self {
        width: 900,
        height: 650,
        scale: 1.,
    };
    pub fn at(self, scale: f64) -> Self {
        Self { scale, ..self }
    }
    pub fn label(self) -> String {
        format!("{}x{}", self.width, self.height)
    }
}

/// Worker replies arrive in bursts; a quiet interval this long ends one settle, unless the state
/// is still busy.
const QUIET: Duration = Duration::from_millis(200);
/// Busy rounds before giving up; each round waits at most one quiet interval for workers.
const SETTLE_ROUNDS: usize = 150;

/// A state's whole window mounted as the native host runs it, with its theme following the
/// state's preferences and the host's keyboard upkeep run where the host runs it.
pub(crate) struct Stage<S: 'static, V> {
    mounted: ViewHarness<S, fn(&mut S) -> V>,
    look: fn(&mut S) -> Look,
    /// Whether a worker still owes the state a reply that changes what it shows.
    busy: fn(&S) -> bool,
    properties: Arc<DefaultProperties>,
    pub frame: Frame,
    /// The native host's keyboard upkeep: default focus in modal surfaces, slips and in-place
    /// edits, and the galley's chosen beat brought into view.
    keyboard: Keyboard,
    /// Problems that do not stop a capture but make a frame less trustworthy.
    pub warnings: Vec<String>,
}
impl<S: 'static, V: WidgetView<S>> Stage<S, V> {
    pub fn new(
        mut state: S,
        make: fn(&mut S) -> V,
        look: fn(&mut S) -> Look,
        busy: fn(&S) -> bool,
        frame: Frame,
    ) -> Self {
        let initial = look(&mut state);
        let mut params = TestHarnessParams::DEFAULT
            .with_size((frame.width, frame.height))
            .with_scale(frame.scale);
        params.background_color = initial.canvas;
        params.panic_on_rewrite_saturation = false;
        let mut mounted = ViewHarness::with_params(state, make, params);
        let harness = mounted.harness_mut();
        harness.set_default_properties(initial.properties.clone());
        for (_, bytes) in recite_writer_session::typography::BUNDLED_FONTS {
            harness
                .render_root()
                .register_fonts(Blob::new(Arc::new(bytes.to_vec())));
        }
        let mut stage = Self {
            mounted,
            look,
            busy,
            properties: initial.properties,
            frame,
            keyboard: Keyboard::default(),
            warnings: vec![],
        };
        stage.settle();
        stage
    }

    pub fn state(&self) -> &S {
        self.mounted.state()
    }
    pub fn state_mut(&mut self) -> &mut S {
        self.mounted.state_mut()
    }
    pub fn harness_mut(&mut self) -> &mut TestHarness<Passthrough> {
        self.mounted.harness_mut()
    }

    /// Deliver actions and worker replies with the host's keyboard upkeep around them, and restyle
    /// as the preferences change, until nothing changes for a quiet interval.
    pub fn settle(&mut self) {
        for _ in 0..SETTLE_ROUNDS {
            let keyboard = &mut self.keyboard;
            self.mounted.settle_with(|root| keyboard.synchronize(root));
            let look = (self.look)(self.mounted.state_mut());
            let restyled = !Arc::ptr_eq(&look.properties, &self.properties);
            if restyled {
                self.mounted
                    .harness_mut()
                    .set_default_properties(look.properties.clone());
                self.properties = look.properties;
            }
            if !restyled
                && !self.mounted.wait_for_message(QUIET)
                && !(self.busy)(self.mounted.state())
            {
                return;
            }
        }
        self.warnings
            .push("did not settle; the frame may show pending work".into());
    }

    /// Change state directly through a named app operation, then let the view catch up.
    pub fn act(&mut self, operation: impl FnOnce(&mut S)) {
        operation(self.mounted.state_mut());
        self.settle();
    }

    /// The shown control named `name`: a node that takes a click or focus, not a heading or
    /// caption of the same name.
    fn find(&mut self, name: &str) -> Option<WidgetId> {
        self.find_where(Query::new().name(name).matching(|node| {
            let data = node.data();
            data.supports_action(Action::Click) || data.supports_action(Action::Focus)
        }))
    }
    fn find_where(&mut self, query: Query<'_>) -> Option<WidgetId> {
        let tag = self.mounted.try_get(query)?;
        Some(self.mounted.harness().get_widget(tag).id())
    }
    fn require(&mut self, name: &str) -> Option<WidgetId> {
        let id = self.find(name);
        if id.is_none() {
            self.warnings
                .push(format!("no live control named {name:?}"));
        }
        id
    }

    /// Where the native host would hang an inline rename's slip, as it measures it.
    pub fn slip_anchor(&mut self) -> Option<(u32, u32)> {
        slip_anchor(self.mounted.harness_mut().render_root())
    }
    /// The bottom-left corner of the control named `name`, in window pixels: where a combobox
    /// slip opened from it hangs, as the native host reports it.
    pub fn corner(&mut self, name: &str) -> Option<(u32, u32)> {
        let id = self.find(name)?;
        let widget = self.mounted.harness().get_widget_with_id(id);
        let ctx = widget.ctx();
        let corner = ctx.window_transform() * ctx.border_box().origin();
        Some((
            size::pixels(corner.x),
            size::pixels(corner.y + ctx.border_box().height()),
        ))
    }

    /// Activate a control the way assistive technology would.
    pub fn activate(&mut self, name: &str) -> bool {
        let Some(id) = self.require(name) else {
            return false;
        };
        self.click(id);
        true
    }
    /// Activate the shown control whose accessible name contains `text`.
    pub fn activate_containing(&mut self, text: &str) -> bool {
        let query = Query::new()
            .name_matching(|name| name.contains(text))
            .matching(|node| node.data().supports_action(Action::Click));
        let Some(id) = self.find_where(query) else {
            self.warnings
                .push(format!("no live control containing {text:?}"));
            return false;
        };
        self.click(id);
        true
    }
    fn click(&mut self, id: WidgetId) {
        self.request(Action::Click, id);
    }
    fn request(&mut self, action: Action, id: WidgetId) {
        self.mounted
            .harness_mut()
            .process_access_event(ActionRequest {
                action,
                target_tree: TreeId::ROOT,
                target_node: id.to_raw().into(),
                data: None,
            });
        self.settle();
    }
    /// Scroll the shown text `text`, such as a chosen line's id, into view the way assistive
    /// technology asks. Where captions repeat it, the last in reading order, so the view scrolls
    /// as far as the text goes.
    pub fn scroll_into_view(&mut self, text: &str) -> bool {
        let Some(&first) = self.mounted.all(Query::new().value(text)).last() else {
            self.warnings.push(format!("no shown text {text:?}"));
            return false;
        };
        let id = self.mounted.harness().get_widget(first).id();
        self.request(Action::ScrollIntoView, id);
        true
    }
    pub fn hover(&mut self, name: &str) -> bool {
        let Some(id) = self.require(name) else {
            return false;
        };
        let target = self.mounted.harness_mut().make_dyn_tag_for_widget(id);
        self.mounted.harness_mut().mouse_move_to(target);
        self.settle();
        true
    }
    /// Hold the primary button down over a control, showing its pressed state.
    pub fn press(&mut self, name: &str) -> bool {
        if !self.hover(name) {
            return false;
        }
        self.mounted
            .harness_mut()
            .mouse_button_press(Some(PointerButton::Primary));
        self.mounted.harness_mut().redraw();
        true
    }
    pub fn release(&mut self) {
        self.mounted
            .harness_mut()
            .mouse_button_release(Some(PointerButton::Primary));
        self.settle();
    }
    pub fn focus(&mut self, name: &str) -> bool {
        let Some(id) = self.require(name) else {
            return false;
        };
        let target = self.mounted.harness_mut().make_dyn_tag_for_widget(id);
        self.mounted.harness_mut().focus_on(target);
        self.settle();
        true
    }
    pub fn tab(&mut self, backwards: bool) {
        self.mounted.harness_mut().press_tab_key(backwards);
        // The native host holds Tab in modal surfaces and radio groups; the gallery walks the same way.
        to_tab_stop(self.mounted.harness_mut().render_root(), backwards);
        self.settle();
    }
    pub fn park_pointer(&mut self) {
        self.mounted.harness_mut().mouse_move((-10., -10.));
        self.mounted.harness_mut().redraw();
    }
    pub fn paste(&mut self, name: &str, text: &str) -> bool {
        if !self.focus(name) {
            return false;
        }
        self.mounted
            .harness_mut()
            .process_text_event(masonry::core::TextEvent::ClipboardPaste(text.into()));
        self.settle();
        true
    }
    /// Advance animation time without new input, for frames between two steps.
    pub fn animate(&mut self, ms: u64) {
        self.mounted.harness_mut().animate_ms(ms);
        self.settle();
    }

    pub fn shot(&mut self, record: &mut Recorder, caption: &str) {
        self.mounted.harness_mut().redraw();
        let image = self.mounted.harness_mut().render();
        let warnings = std::mem::take(&mut self.warnings);
        record.frame(
            caption,
            &image,
            self.mounted.harness(),
            self.frame,
            &warnings,
        );
    }
}
