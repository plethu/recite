//! Place a floating surface by padding inside a layer without the padding taking pointer events.
//! A padded box answers presses across its whole area, so a slip positioned that way would hide
//! the controls around it from the pointer; this box answers none, and what lies beneath still
//! takes them wherever the surface is not.
use xilem::{
    Pod, ViewCtx, WidgetView,
    core::{MessageCtx, MessageResult, Mut, View, ViewId, ViewMarker, ViewPathTracker},
    masonry::{
        accesskit::{Node, Role},
        core::{
            AccessCtx, ChildrenIds, LayoutCtx, MeasureCtx, NewWidget, NoAction, PaintCtx,
            PropertiesRef, RegisterCtx, Widget, WidgetMut, WidgetPod,
        },
        imaging::Painter,
        kurbo::{Axis, Point, Size},
        layout::Length,
        layout::{LayoutSize, LenReq},
        properties::Padding,
    },
};

pub(crate) struct PlacedBox {
    child: WidgetPod<dyn Widget>,
}
impl PlacedBox {
    fn child_mut<'t>(this: &'t mut WidgetMut<'_, Self>) -> WidgetMut<'t, dyn Widget> {
        this.ctx.get_mut(&mut this.widget.child)
    }
}
impl Widget for PlacedBox {
    type Action = NoAction;
    fn accepts_pointer_interaction(&self) -> bool {
        false
    }
    fn register_children(&mut self, ctx: &mut RegisterCtx<'_>) {
        ctx.register_child(&mut self.child);
    }
    fn measure(
        &mut self,
        ctx: &mut MeasureCtx<'_>,
        _: &PropertiesRef<'_>,
        axis: Axis,
        request: LenReq,
        cross: Option<Length>,
    ) -> Length {
        // As a box without a size of its own: the child is offered what this box is offered,
        // so a surface that hugs its content up to the room it has still finds that room.
        ctx.compute_length(
            &mut self.child,
            request.into(),
            LayoutSize::maybe(axis.cross(), cross),
            axis,
            cross,
        )
    }
    fn measure_baselines(
        &mut self,
        ctx: &mut MeasureCtx<'_>,
        _: &PropertiesRef<'_>,
        size: Size,
    ) -> Option<(f64, f64)> {
        Some(ctx.derived_baselines(&mut self.child, size, Point::ORIGIN))
    }

    fn layout(&mut self, ctx: &mut LayoutCtx<'_>, _: &PropertiesRef<'_>, size: Size) {
        ctx.run_layout(&mut self.child, size);
        ctx.place_child(&mut self.child, Point::ORIGIN);
        ctx.derive_baselines(&self.child);
    }
    fn paint(&mut self, _: &mut PaintCtx<'_>, _: &PropertiesRef<'_>, _: &mut Painter<'_>) {}
    fn accessibility_role(&self) -> Role {
        Role::GenericContainer
    }
    fn accessibility(&mut self, _: &mut AccessCtx<'_>, _: &PropertiesRef<'_>, _: &mut Node) {}
    fn children_ids(&self) -> ChildrenIds {
        ChildrenIds::from_slice(&[self.child.id()])
    }
}

pub(crate) struct Placed<V> {
    padding: Padding,
    child: V,
}
/// `child` inset by `padding` within the space it is offered, the padding open to the pointer.
pub(crate) fn placed<V>(padding: Padding, child: V) -> Placed<V> {
    Placed { padding, child }
}
impl<V> ViewMarker for Placed<V> {}
impl<S: 'static, V: WidgetView<S>> View<S, (), ViewCtx> for Placed<V> {
    type Element = Pod<PlacedBox>;
    type ViewState = V::ViewState;
    fn build(&self, ctx: &mut ViewCtx, state: &mut S) -> (Self::Element, Self::ViewState) {
        let (child, local) = ctx.with_id(ViewId::new(0), |ctx| self.child.build(ctx, state));
        let placed = PlacedBox {
            child: NewWidget::erased(child.new_widget).to_pod(),
        };
        (Pod::new_with_props(placed, self.padding), local)
    }
    fn rebuild(
        &self,
        previous: &Self,
        local: &mut Self::ViewState,
        ctx: &mut ViewCtx,
        mut pod: Mut<'_, Self::Element>,
        state: &mut S,
    ) {
        if self.padding != previous.padding {
            pod.insert_prop(self.padding);
        }
        ctx.with_id(ViewId::new(0), |ctx| {
            self.child.rebuild(
                &previous.child,
                local,
                ctx,
                PlacedBox::child_mut(&mut pod).downcast(),
                state,
            );
        });
    }
    fn teardown(
        &self,
        local: &mut Self::ViewState,
        ctx: &mut ViewCtx,
        mut pod: Mut<'_, Self::Element>,
    ) {
        ctx.with_id(ViewId::new(0), |ctx| {
            self.child
                .teardown(local, ctx, PlacedBox::child_mut(&mut pod).downcast())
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
        self.child.message(
            local,
            message,
            PlacedBox::child_mut(&mut pod).downcast(),
            state,
        )
    }
}
