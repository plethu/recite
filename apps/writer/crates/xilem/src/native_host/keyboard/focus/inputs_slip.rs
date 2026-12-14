//! The Configure preview slip floats over the preview's paper, so it is placed in that layer,
//! measured whenever the preview shows so the slip opens in place.
use super::*;
use crate::app::keyboard::{SlipHead, SlipHost};
use crate::presentation::tokens::size;
use recite_writer_app::trial::InputsAnchor;
use xilem::masonry::widgets::{SizedBox, ZStack};

#[derive(Default)]
pub(super) struct InputsSlip {
    /// The layer the slip floats in, as last found; the preview keeps it mounted while hidden.
    host: Option<WidgetId>,
    /// The head the slip hangs under, within that layer.
    head: Option<WidgetId>,
    /// What the slip was last told of its surroundings.
    anchor: Option<InputsAnchor>,
    /// The open slip was just placed somewhere new, so its focused value is shown again.
    moved: bool,
}
impl InputsSlip {
    pub(super) fn place(&mut self, root: &mut RenderRoot, context: &Context) {
        // Looked for in the hidden preview too, so it is found once and then remembered.
        self.host =
            super::super::remembered(root, self.host, root.get_subwindow_root(0), |widget| {
                widget
                    .downcast::<ZStack>()
                    .is_some_and(|host| host.get_prop::<SlipHost>().0)
            });
        let Some(host) = self
            .host
            .and_then(|id| root.get_widget(id))
            .filter(|host| !host.ctx().is_stashed())
        else {
            self.anchor = None;
            return;
        };
        let (left, top, height) = window_box(host);
        self.head = super::super::remembered(root, self.head, host, |widget| {
            !widget.ctx().is_stashed()
                && widget
                    .downcast::<SizedBox>()
                    .is_some_and(|head| head.get_prop::<SlipHead>().0)
        });
        let Some(head) = self.head.and_then(|id| root.get_widget(id)).map(bottom) else {
            self.anchor = None;
            return;
        };
        let open = context.modal == Some(Modal::PreviewInputs);
        // Measured only while open; the app keeps the last place it was told.
        let x = open
            .then(|| slip_anchor(root))
            .flatten()
            .map(|corner| corner.0.saturating_sub(left));
        let anchor = InputsAnchor {
            x,
            head: head.saturating_sub(top),
            height,
        };
        if self.anchor != Some(anchor) {
            // A move leaves the scroll that showed the focused value in the old geometry: show
            // it again once the move has settled.
            self.moved = open;
            self.anchor = Some(anchor);
            let _ = context.proxy.message(Invocation {
                action: Action::PlaceInputsSlip(anchor),
                generation: context.generation,
            });
        } else if std::mem::take(&mut self.moved) {
            super::super::panes::reveal_focused_entry(root);
        }
    }
}

/// The origin and height of the host, in window coordinates.
fn window_box(host: WidgetRef<'_, dyn Widget>) -> (u32, u32, u32) {
    let origin = host.ctx().window_transform() * host.ctx().border_box().origin();
    (
        size::pixels(origin.x),
        size::pixels(origin.y),
        size::pixels(host.ctx().border_box().height()),
    )
}
/// The bottom edge of `head`, in window coordinates.
fn bottom(head: WidgetRef<'_, dyn Widget>) -> u32 {
    let corner = head.ctx().window_transform() * head.ctx().border_box().origin();
    size::pixels(corner.y + head.ctx().border_box().height())
}
