//! A press outside the Configure preview slip puts it away, as Esc does. The slip has no backdrop,
//! so the press goes no further: it closes the slip and does not also act on what lies beneath.
use super::*;
use crate::app::keyboard::ModalSurface;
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
    /// Whether this button event belongs to a press outside the slip, which then dismisses it.
    pub(super) fn button(
        &mut self,
        root: &RenderRoot,
        button: MouseButton,
        state: ElementState,
    ) -> bool {
        if state == ElementState::Released {
            return self.swallowed.take_if(|held| *held == button).is_some();
        }
        let Some(context) = root
            .get_widget_with_tag(TAG)
            .and_then(|widget| widget.get_prop::<KeyboardContext>().0.clone())
        else {
            return false;
        };
        if context.modal != Some(Modal::PreviewInputs) || context.picker_open {
            return false;
        }
        let Some(pointer) = self.pointer else {
            return false;
        };
        let surfaces = surfaces(root);
        if surfaces.is_empty() || surfaces.iter().any(|surface| surface.contains(pointer)) {
            return false;
        }
        self.swallowed = Some(button);
        let _ = context.proxy.message(Invocation {
            action: Action::DismissModal(Modal::PreviewInputs),
            generation: context.generation,
        });
        true
    }
}
/// The window rectangles of the mounted modal surfaces.
fn surfaces(root: &RenderRoot) -> Vec<Rect> {
    let mut found = Vec::new();
    let mut pending = vec![root.get_layer_root(0)];
    while let Some(widget) = pending.pop() {
        if widget.ctx().is_stashed() {
            continue;
        }
        if widget
            .downcast::<SizedBox>()
            .is_some_and(|surface| surface.get_prop::<ModalSurface>().0)
        {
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
    found
}
