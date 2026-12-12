use xilem::masonry::{
    accesskit::{Node, Role},
    core::{
        AccessCtx, ChildrenIds, LayoutCtx, MeasureCtx, NewWidget, NoAction, PaintCtx,
        PropertiesRef, RegisterCtx, Widget, WidgetMut, WidgetPod,
    },
    imaging::Painter,
    kurbo::{Axis, Point, Size},
    layout::{LenReq, Length},
};

/// How far a child reaches past the size it reports, along which axis, and the share of the reach
/// that lies before its leading edge (above, or to the left) rather than after.
#[derive(Clone, Copy, PartialEq)]
pub(crate) struct Reach {
    axis: Axis,
    length: f64,
    before: f64,
}
impl Reach {
    pub fn new(axis: Axis, length: f64, before: f64) -> Self {
        Self {
            axis,
            length: length.max(0.),
            before: before.clamp(0., 1.),
        }
    }
    fn along(self, axis: Axis) -> f64 {
        if axis == self.axis { self.length } else { 0. }
    }
}

/// Lays its child out `reach` larger than the size it reports, so the child overlaps its
/// neighbours' spacing, or the space beside its column, without adding to it.
pub(crate) struct Overhang {
    child: WidgetPod<dyn Widget>,
    reach: Reach,
}
impl Overhang {
    pub fn new(child: NewWidget<impl Widget + ?Sized>, reach: Reach) -> Self {
        Self {
            child: child.erased().to_pod(),
            reach,
        }
    }
    pub fn child_mut<'t>(this: &'t mut WidgetMut<'_, Self>) -> WidgetMut<'t, dyn Widget> {
        this.ctx.get_mut(&mut this.widget.child)
    }
    pub fn set_reach(this: &mut WidgetMut<'_, Self>, reach: Reach) {
        this.widget.reach = reach;
        this.ctx.request_layout();
    }
}
impl Widget for Overhang {
    type Action = NoAction;
    fn register_children(&mut self, ctx: &mut RegisterCtx<'_>) {
        ctx.register_child(&mut self.child);
    }
    fn measure(
        &mut self,
        ctx: &mut MeasureCtx<'_>,
        _: &PropertiesRef<'_>,
        axis: Axis,
        _: LenReq,
        cross: Option<Length>,
    ) -> Length {
        let length = ctx.redirect_measurement(&mut self.child, axis, cross);
        Length::px((length.get() - self.reach.along(axis)).max(0.))
    }
    fn measure_baselines(
        &mut self,
        ctx: &mut MeasureCtx<'_>,
        _: &PropertiesRef<'_>,
        size: Size,
    ) -> Option<(f64, f64)> {
        let (wider, taller) = (
            self.reach.along(Axis::Horizontal),
            self.reach.along(Axis::Vertical),
        );
        Some(ctx.derived_baselines(
            &mut self.child,
            Size::new(size.width + wider, size.height + taller),
            Point::new(-wider * self.reach.before, -taller * self.reach.before),
        ))
    }

    fn layout(&mut self, ctx: &mut LayoutCtx<'_>, _: &PropertiesRef<'_>, size: Size) {
        let (wider, taller) = (
            self.reach.along(Axis::Horizontal),
            self.reach.along(Axis::Vertical),
        );
        ctx.run_layout(
            &mut self.child,
            Size::new(size.width + wider, size.height + taller),
        );
        ctx.place_child(
            &mut self.child,
            Point::new(-wider * self.reach.before, -taller * self.reach.before),
        );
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
