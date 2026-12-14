//! Counts the walks that pass through a mounted view, such as the native host's searches of the
//! window, which all start at its root.
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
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
        layout::{LenReq, Length},
    },
};

/// How many times anything has listed the children of the view `counted` wraps.
#[derive(Clone, Default)]
pub(crate) struct Walks(Arc<AtomicUsize>);
impl Walks {
    pub fn take(&self) -> usize {
        self.0.swap(0, Ordering::Relaxed)
    }
}

/// `child`, laid out as it would be alone, counting every walk that passes through it.
pub(crate) fn counted<V>(child: V, walks: Walks) -> Counted<V> {
    Counted { child, walks }
}
pub(crate) struct Counted<V> {
    child: V,
    walks: Walks,
}
pub(crate) struct Counter {
    child: WidgetPod<dyn Widget>,
    walks: Walks,
}
impl Counter {
    fn child_mut<'t>(this: &'t mut WidgetMut<'_, Self>) -> WidgetMut<'t, dyn Widget> {
        this.ctx.get_mut(&mut this.widget.child)
    }
}
impl Widget for Counter {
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
        ctx.redirect_measurement(&mut self.child, axis, cross)
    }
    fn layout(&mut self, ctx: &mut LayoutCtx<'_>, _: &PropertiesRef<'_>, size: Size) {
        ctx.run_layout(&mut self.child, size);
        ctx.place_child(&mut self.child, Point::ORIGIN);
    }
    fn paint(&mut self, _: &mut PaintCtx<'_>, _: &PropertiesRef<'_>, _: &mut Painter<'_>) {}
    fn accessibility_role(&self) -> Role {
        Role::GenericContainer
    }
    fn accessibility(&mut self, _: &mut AccessCtx<'_>, _: &PropertiesRef<'_>, _: &mut Node) {}
    fn children_ids(&self) -> ChildrenIds {
        self.walks.0.fetch_add(1, Ordering::Relaxed);
        ChildrenIds::from_slice(&[self.child.id()])
    }
}
impl<V> ViewMarker for Counted<V> {}
impl<S: 'static, V: WidgetView<S>> View<S, (), ViewCtx> for Counted<V> {
    type Element = Pod<Counter>;
    type ViewState = V::ViewState;
    fn build(&self, ctx: &mut ViewCtx, state: &mut S) -> (Self::Element, Self::ViewState) {
        let (child, local) = ctx.with_id(ViewId::new(0), |ctx| self.child.build(ctx, state));
        let counter = Counter {
            child: NewWidget::erased(child.new_widget).to_pod(),
            walks: self.walks.clone(),
        };
        (ctx.create_pod(counter), local)
    }
    fn rebuild(
        &self,
        previous: &Self,
        local: &mut Self::ViewState,
        ctx: &mut ViewCtx,
        mut element: Mut<'_, Self::Element>,
        state: &mut S,
    ) {
        ctx.with_id(ViewId::new(0), |ctx| {
            let mut child = Counter::child_mut(&mut element);
            self.child
                .rebuild(&previous.child, local, ctx, child.downcast(), state);
        });
    }
    fn teardown(
        &self,
        local: &mut Self::ViewState,
        ctx: &mut ViewCtx,
        mut element: Mut<'_, Self::Element>,
    ) {
        ctx.with_id(ViewId::new(0), |ctx| {
            self.child
                .teardown(local, ctx, Counter::child_mut(&mut element).downcast());
        });
    }
    fn message(
        &self,
        local: &mut Self::ViewState,
        message: &mut MessageCtx,
        mut element: Mut<'_, Self::Element>,
        state: &mut S,
    ) -> MessageResult<()> {
        if message.take_first() != Some(ViewId::new(0)) {
            return MessageResult::Stale;
        }
        self.child.message(
            local,
            message,
            Counter::child_mut(&mut element).downcast(),
            state,
        )
    }
}
