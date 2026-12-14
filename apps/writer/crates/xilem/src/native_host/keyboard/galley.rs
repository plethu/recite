//! The galley keeps its place. A newly chosen beat's heading is brought to the top of the sheet,
//! and the running head shows once the scene title has scrolled out of the sheet.
use super::*;
use crate::presentation::running::RunningHead;
use crate::presentation::space;
use crate::view::{ReadingViewport, SelectedBeat};
use xilem::masonry::{
    core::WidgetRef,
    kurbo::Point,
    widgets::{Flex, Portal},
};

/// Scrolled further than this, the scene title has left the sheet and the running head shows.
const TITLE: f64 = 72.;
/// A chosen beat's heading lands a group's space below the running head.
const LEAD: f64 = space::GROUPS;
/// The running head's height at 100%, until a shown head has been measured.
const HEAD: f64 = 33.;

pub(crate) struct Galley {
    /// The manuscript's viewport as last found.
    portal: Option<WidgetId>,
    /// The running head over the sheet as last found.
    running: Option<WidgetId>,
    /// The reading the galley last brought into view.
    seen: Option<ReadingViewport>,
    /// A newly chosen beat waits for layout before its heading is measured.
    pending: bool,
    /// The running head's height as last laid out, which grows with the interface scale.
    head: f64,
    /// Where the galley last scrolled to, so a correction never undoes the writer's own scroll.
    revealed: Option<f64>,
}
impl Default for Galley {
    fn default() -> Self {
        Self {
            portal: None,
            running: None,
            seen: None,
            pending: false,
            head: HEAD,
            revealed: None,
        }
    }
}
impl Galley {
    pub fn synchronize(&mut self, root: &mut RenderRoot) {
        let Some((portal, scope)) = reading::manuscript(root, self.portal)
            .map(|portal| (portal.id(), portal.get_prop::<ReadingViewport>().clone()))
        else {
            self.portal = None;
            return;
        };
        self.portal = Some(portal);
        if self
            .seen
            .as_ref()
            .is_none_or(|seen| *seen != scope && !scope.shifted_from(seen))
        {
            self.pending = true;
        }
        self.seen = Some(scope);
        if self.pending && !root.needs_rewrite_passes() {
            self.pending = false;
            self.revealed = reveal_selected(root, portal, self.head + LEAD);
        }
        let Some(height) = self.show_running_head(root, portal) else {
            return;
        };
        // A head first measured at another height (another interface scale) would cover the
        // heading just brought up; bring it clear again unless the writer has scrolled since.
        if (height - self.head).abs() > 0.5 {
            self.head = height;
            self.pending = self.revealed.is_some() && self.revealed == viewport(root, portal);
        }
    }
    /// Show the running head over the sheet once its manuscript has scrolled past the title.
    /// Returns the height of a head that was already shown and laid out. A stashed sheet, as
    /// Script under the Map workspace, is left until it shows again.
    fn show_running_head(&mut self, root: &mut RenderRoot, portal: WidgetId) -> Option<f64> {
        if root.get_widget(portal)?.ctx().is_stashed() {
            return None;
        }
        let scrolled = viewport(root, portal)? > TITLE;
        self.running =
            super::remembered(root, self.running, root.get_subwindow_root(0), |widget| {
                widget.downcast::<RunningHead>().is_some()
            });
        let id = self.running?;
        let head = root.get_widget(id)?;
        if head.downcast::<RunningHead>()?.inner().is_shown() == scrolled {
            return scrolled.then(|| head.ctx().border_box().height());
        }
        root.edit_widget(id, |mut widget| {
            RunningHead::set_shown(&mut widget.downcast::<RunningHead>(), scrolled);
        });
        None
    }
}

/// Scroll so the selected beat's heading sits near the top of the sheet; the first beat keeps the
/// scene title in view.
/// The heading lands `lead` below the sheet's top edge. Returns where the galley scrolled to.
fn reveal_selected(root: &mut RenderRoot, portal: WidgetId, lead: f64) -> Option<f64> {
    let (target, first) = root
        .get_widget(portal)
        .and_then(|widget| widget.downcast::<Portal<Flex>>())
        .and_then(|portal| heading_offset(&portal))?;
    // The scene's first beat shows the scene title above it at every interface scale; any other
    // heading lands whole below the running head, never cut by the sheet's top edge.
    let y = if first || target < TITLE + lead {
        0.
    } else {
        target - lead
    };
    root.edit_widget(portal, |mut widget| {
        let mut portal = widget.downcast::<Portal<Flex>>();
        Portal::set_viewport_pos(&mut portal, Point::new(0., y));
    });
    viewport(root, portal)
}

fn viewport(root: &RenderRoot, portal: WidgetId) -> Option<f64> {
    root.get_widget(portal)
        .and_then(|widget| widget.downcast::<Portal<Flex>>())
        .map(|portal| portal.get_viewport_pos().y)
}

/// The selected beat heading's top in the manuscript content's coordinates, and whether its beat
/// opens the scene.
fn heading_offset(portal: &WidgetRef<'_, Portal<Flex>>) -> Option<(f64, bool)> {
    let bounds = portal
        .ctx()
        .window_transform()
        .transform_rect_bbox(portal.ctx().content_box());
    let origin = bounds.y0 - portal.get_viewport_pos().y;
    let mut pending = portal.as_dyn().children();
    while let Some(widget) = pending.pop() {
        if widget.ctx().is_stashed() {
            continue;
        }
        if let Some(SelectedBeat(true, first)) = widget
            .downcast::<Flex>()
            .map(|flex| *flex.get_prop::<SelectedBeat>())
        {
            let top = widget
                .ctx()
                .window_transform()
                .transform_rect_bbox(widget.ctx().border_box())
                .y0;
            return Some((top - origin, first));
        }
        pending.extend(widget.children());
    }
    None
}

#[cfg(test)]
mod tests;
