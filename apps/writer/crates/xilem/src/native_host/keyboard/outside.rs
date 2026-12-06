//! A primary press outside a surface that closes on one puts it away, as Esc does. The press goes
//! no further, so it does not also act on what lies beneath. The head the surface hangs under
//! counts as inside: its actions, such as Restart preview, act at once and leave the slip open.
use super::*;
use crate::app::keyboard::{ModalSurface, SlipHead};
use xilem::masonry::kurbo::{Point, Rect};
use xilem::masonry::widgets::SizedBox;
use xilem::winit::dpi::PhysicalPosition;
use xilem::winit::event::MouseButton;

#[derive(Default)]
pub(super) struct Outside {
    /// The pointer in logical window coordinates, while it is over the window.
    pointer: Option<Point>,
    /// The button whose press dismissed the slip, so that its release goes no further either.
    swallowed: Option<MouseButton>,
}
impl Outside {
    pub(super) fn moved(&mut self, root: &RenderRoot, position: PhysicalPosition<f64>) {
        let scale = root.scale_factor();
        self.pointer = Some(Point::new(position.x / scale, position.y / scale));
    }
    pub(super) fn left(&mut self) {
        self.pointer = None;
    }
    /// Whether this button event belongs to a press outside the surface, which then dismisses it.
    /// While text is being composed the press is left to the field, so nothing uncommitted is lost.
    pub(super) fn button(
        &mut self,
        root: &RenderRoot,
        button: MouseButton,
        state: ElementState,
        composing: bool,
    ) -> bool {
        if state == ElementState::Released {
            return self.swallowed.take_if(|held| *held == button).is_some();
        }
        if button != MouseButton::Left || composing {
            return false;
        }
        let Some(context) = root
            .get_widget_with_tag(TAG)
            .and_then(|widget| widget.get_prop::<KeyboardContext>().0.clone())
        else {
            return false;
        };
        let Some(modal) = context
            .modal
            .filter(|modal| modal.closes_on_outside_press() && !context.picker_open)
        else {
            return false;
        };
        let Some(pointer) = self.pointer else {
            return false;
        };
        let inside = inside(root);
        if inside.is_empty() || inside.iter().any(|area| area.contains(pointer)) {
            return false;
        }
        self.swallowed = Some(button);
        let _ = context.proxy.message(Invocation {
            action: Action::DismissModal(modal),
            generation: context.generation,
        });
        true
    }
}
/// The window rectangles that count as inside: the mounted modal surfaces and the head they hang
/// under. Empty when no surface is mounted.
fn inside(root: &RenderRoot) -> Vec<Rect> {
    let mut found = Vec::new();
    let mut surfaces = false;
    let mut pending = vec![root.get_layer_root(0)];
    while let Some(widget) = pending.pop() {
        if widget.ctx().is_stashed() {
            continue;
        }
        let mark = widget.downcast::<SizedBox>().map(|area| {
            (
                area.get_prop::<ModalSurface>().0,
                area.get_prop::<SlipHead>().0,
            )
        });
        if let Some((surface, head)) = mark
            && (surface || head)
        {
            surfaces |= surface;
            found.push(
                widget
                    .ctx()
                    .window_transform()
                    .transform_rect_bbox(widget.ctx().border_box()),
            );
            continue;
        }
        pending.extend(widget.children());
    }
    if !surfaces {
        found.clear();
    }
    found
}
