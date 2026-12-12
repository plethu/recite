//! Let a control reach past the space its row gives it: the child keeps its full size and
//! baselines while the row counts it `reach` smaller. A tall target beside short text no longer
//! spreads the rows apart, and a control can hang its padding and marks outside its column.
#[cfg(test)]
mod tests;
mod widget;
use widget::{Overhang, Reach};
use xilem::{
    Pod, ViewCtx, WidgetView,
    core::{MessageCtx, MessageResult, Mut, View, ViewId, ViewMarker, ViewPathTracker},
    masonry::{kurbo::Axis, properties::Dimensions},
};

pub(crate) struct Overhung<V>(V, Reach);
/// `child`, `reach` taller than its row counts it: half the reach above and half below.
pub(crate) fn overhang<V>(child: V, reach: f64) -> Overhung<V> {
    Overhung(child, Reach::new(Axis::Vertical, reach, 0.5))
}
/// `child`, `reach` taller than its row counts it, all of the reach below, such as a caption
/// that hangs from a label into the spacing under its row.
pub(crate) fn hang_below<V>(child: V, reach: f64) -> Overhung<V> {
    Overhung(child, Reach::new(Axis::Vertical, reach, 0.))
}
/// `child`, `reach` wider than its row counts it, all of the reach before its leading edge, such
/// as a control whose chevron and padding hang outside the column its words fill.
pub(crate) fn hang_before<V>(child: V, reach: f64) -> Overhung<V> {
    Overhung(child, Reach::new(Axis::Horizontal, reach, 1.))
}
impl<V> ViewMarker for Overhung<V> {}
impl<S: 'static, V: WidgetView<S>> View<S, (), ViewCtx> for Overhung<V> {
    type Element = Pod<Overhang>;
    type ViewState = V::ViewState;
    fn build(&self, ctx: &mut ViewCtx, state: &mut S) -> (Self::Element, Self::ViewState) {
        let (child, local) = ctx.with_id(ViewId::new(0), |ctx| self.0.build(ctx, state));
        (
            Pod::new_with_props(Overhang::new(child.new_widget, self.1), Dimensions::AUTO),
            local,
        )
    }
    fn rebuild(
        &self,
        previous: &Self,
        local: &mut Self::ViewState,
        ctx: &mut ViewCtx,
        mut pod: Mut<'_, Self::Element>,
        state: &mut S,
    ) {
        ctx.with_id(ViewId::new(0), |ctx| {
            self.0.rebuild(
                &previous.0,
                local,
                ctx,
                Overhang::child_mut(&mut pod).downcast(),
                state,
            );
        });
        if self.1 != previous.1 {
            Overhang::set_reach(&mut pod, self.1);
        }
    }
    fn teardown(
        &self,
        local: &mut Self::ViewState,
        ctx: &mut ViewCtx,
        mut pod: Mut<'_, Self::Element>,
    ) {
        ctx.with_id(ViewId::new(0), |ctx| {
            self.0
                .teardown(local, ctx, Overhang::child_mut(&mut pod).downcast())
        });
    }
    fn message(
        &self,
        local: &mut Self::ViewState,
        message: &mut MessageCtx,
        mut pod: Mut<'_, Self::Element>,
        state: &mut S,
    ) -> MessageResult<()> {
        if message.take_first() != Some(ViewId::new(0)) {
            return MessageResult::Stale;
        }
        self.0.message(
            local,
            message,
            Overhang::child_mut(&mut pod).downcast(),
            state,
        )
    }
}
