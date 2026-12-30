//! Frontend views and native glue over `recite_writer_app::map::input`.
pub(crate) use recite_writer_app::map::input::*;
#[cfg(test)]
mod tests;
mod view;
pub(super) use view::input;

use super::Detail;
use std::any::TypeId;
use xilem::peniko::Color;
mod events;
mod focus;
mod pan;
mod press;
use xilem::masonry::widgets;
use xilem::masonry::{
    accesskit::{Action, Node, Role},
    core::{
        self, AccessCtx, AccessEvent, ChildrenIds, ComposeCtx, EventCtx, LayoutCtx, MeasureCtx,
        NewWidget, PaintCtx, PropertiesMut, PropertiesRef, RegisterCtx, TextEvent, Update,
        UpdateCtx, Widget, WidgetMut, WidgetPod,
    },
    imaging::Painter,
    kurbo::{Axis, Point, Size, Stroke, Vec2},
    layout::{LenReq, Length},
    properties::{BorderColor, CornerRadius},
};

#[derive(Debug)]
pub enum NativeAction {
    Input(Input),
    FocusTarget {
        target: core::WidgetId,
        token: FocusToken,
    },
}
impl From<Input> for NativeAction {
    fn from(input: Input) -> Self {
        Self::Input(input)
    }
}
#[derive(Clone, Copy)]
struct PointerPress {
    button: Option<xilem::views::PointerButton>,
    motion: Motion,
}
#[derive(Clone, Copy)]
enum Motion {
    ClickCandidate(Point),
    Dragging,
}
/// The keyboard focus ring colour of a beat card, whose own border shows selection instead.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct CardFocus(pub Color);
impl core::Property for CardFocus {
    fn static_default() -> &'static Self {
        static NONE: CardFocus = CardFocus(Color::TRANSPARENT);
        &NONE
    }
}
impl Default for CardFocus {
    fn default() -> Self {
        *<Self as core::Property>::static_default()
    }
}
impl core::UsesProperty<CardFocus> for InputWidget {}

pub struct InputWidget {
    child: WidgetPod<dyn Widget>,
    kind: Kind,
    vim: bool,
    press: Option<PointerPress>,
    focus: Option<FocusRequest>,
    clicks: u8,
    pan: pan::LocalPan,
}
impl InputWidget {
    fn new(child: NewWidget<impl Widget + ?Sized>, kind: Kind, vim: bool) -> Self {
        Self {
            child: child.erased().to_pod(),
            kind,
            vim,
            press: None,
            focus: None,
            clicks: 0,
            pan: pan::LocalPan::default(),
        }
    }
    fn child_mut<'t>(this: &'t mut WidgetMut<'_, Self>) -> WidgetMut<'t, dyn Widget> {
        this.ctx.get_mut(&mut this.widget.child)
    }
    fn configure(this: &mut WidgetMut<'_, Self>, kind: &Kind, vim: bool) {
        if this.widget.kind != *kind {
            this.widget.kind = kind.clone();
            this.ctx.request_accessibility_update();
        }
        this.widget.vim = vim;
    }
}
impl Widget for InputWidget {
    type Action = NativeAction;
    fn property_changed(&mut self, ctx: &mut UpdateCtx<'_>, property_type: TypeId) {
        if property_type == TypeId::of::<CardFocus>() {
            ctx.request_paint_only();
        }
    }
    fn on_action(
        &mut self,
        ctx: &mut core::ActionCtx<'_>,
        _: &mut PropertiesMut<'_>,
        action: &core::ErasedAction,
        source: core::WidgetId,
    ) {
        if self.kind.is_card()
            && source == self.child.id()
            && let Some(press) = action.downcast_ref::<widgets::ButtonPress>()
        {
            let clicks = std::mem::take(&mut self.clicks);
            if clicks == 2 && press.button == Some(xilem::views::PointerButton::Primary) {
                ctx.submit_action::<NativeAction>(Input::Rename);
                ctx.set_handled();
                return;
            }
        }
        self.overview_focus_action(ctx, action, source);
        self.focus_action(ctx, action);
    }
    fn register_children(&mut self, ctx: &mut RegisterCtx<'_>) {
        ctx.register_child(&mut self.child);
    }
    fn on_pointer_event(
        &mut self,
        ctx: &mut EventCtx<'_>,
        _: &mut PropertiesMut<'_>,
        event: &core::PointerEvent,
    ) {
        self.pointer(ctx, event);
    }
    fn on_text_event(
        &mut self,
        ctx: &mut EventCtx<'_>,
        _: &mut PropertiesMut<'_>,
        event: &TextEvent,
    ) {
        self.keyboard(ctx, event);
    }
    fn on_access_event(
        &mut self,
        ctx: &mut EventCtx<'_>,
        _: &mut PropertiesMut<'_>,
        event: &AccessEvent,
    ) {
        // Masonry would pan the card's ancestors by its layout offset, but the map places cards
        // by transform, so Writer reveals the beat from its own geometry.
        if (self.kind.is_card() || matches!(self.kind, Kind::Grip(_)))
            && event.action == Action::ScrollIntoView
        {
            ctx.submit_action::<NativeAction>(Input::Reveal);
            ctx.set_handled();
            return;
        }
        if ctx.target() == ctx.widget_id() && event.action == Action::Click {
            if self.kind.is_card() {
                ctx.submit_action::<NativeAction>(Input::Focus);
            } else {
                ctx.request_focus();
            }
            ctx.set_handled();
        }
    }
    fn on_anim_frame(&mut self, ctx: &mut UpdateCtx<'_>, _: &mut PropertiesMut<'_>, interval: u64) {
        self.settle_wheel_pan(ctx, interval);
    }
    fn update(&mut self, ctx: &mut UpdateCtx<'_>, _: &mut PropertiesMut<'_>, event: &Update) {
        if *event == Update::WidgetAdded {
            self.request_card_focus(ctx);
        }
        if matches!(event, Update::FocusChanged(_)) {
            ctx.request_paint_only();
        }
        if self.kind.is_card() && matches!(event, Update::ChildFocusChanged(_)) {
            ctx.request_paint_only();
        }
        if self.kind.is_card() && *event == Update::ChildFocusChanged(true) {
            ctx.submit_action::<NativeAction>(Input::Focus);
        }
        if self.kind.is_card()
            && let Update::ChildHoveredChanged(hovered) = event
        {
            ctx.submit_action::<NativeAction>(Input::Hover(*hovered));
        }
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
        if matches!(self.kind, Kind::Viewport(_)) {
            ctx.set_clip_path(size.to_rect());
        }
    }
    fn compose(&mut self, ctx: &mut ComposeCtx<'_>) {
        ctx.set_child_scroll_translation(&mut self.child, self.pan.offset());
    }
    fn paint(
        &mut self,
        ctx: &mut PaintCtx<'_>,
        props: &PropertiesRef<'_>,
        painter: &mut Painter<'_>,
    ) {
        // Paint the card frame without reserving a second border inside the native
        // Button's hit box. Its accessibility and pointer bounds remain the full card.
        if self.kind.is_card() {
            let color = props.get::<BorderColor>(ctx.property_cache()).color;
            let radius = props.get::<CornerRadius>(ctx.property_cache()).radius.get();
            painter
                .stroke(
                    ctx.border_box().inset(-0.5).to_rounded_rect(radius),
                    &Stroke::new(1.),
                    color,
                )
                .draw();
        }
        if ctx.is_focus_target() || (self.kind.is_card() && ctx.has_focus_target()) {
            let color = if self.kind.is_card() {
                props.get::<CardFocus>(ctx.property_cache()).0
            } else {
                props.get::<BorderColor>(ctx.property_cache()).color
            };
            painter
                .stroke(ctx.border_box().inset(-1.), &Stroke::new(2.), color)
                .draw();
        }
    }
    fn children_ids(&self) -> ChildrenIds {
        ChildrenIds::from_slice(&[self.child.id()])
    }
    fn accepts_focus(&self) -> bool {
        !self.kind.is_card()
    }
    fn accessibility_role(&self) -> Role {
        if matches!(self.kind, Kind::Grip(_)) {
            Role::Button
        } else if self.kind.is_card() {
            Role::ListItem
        } else {
            // A named, described pane, as Writer's other panes are: platform adapters skip a
            // generic container unless it has focus, so its name and help would go unheard.
            Role::Group
        }
    }
    fn accessibility(&mut self, _: &mut AccessCtx<'_>, _: &PropertiesRef<'_>, node: &mut Node) {
        match &self.kind {
            Kind::Viewport(detail) => {
                node.set_label("Scene map");
                if *detail == Detail::Overview {
                    node.set_description("Structural overview. Click or use arrows to select a beat at reading size. Enter opens Script; Go to and the outline reach every beat.");
                    return;
                }
                node.set_description("Arrow keys select a beat. Enter opens its script. Drag empty space to pan; Control plus scroll zooms.");
            }
            Kind::Grip(title) => {
                node.set_label(format!("Move {title}"));
                node.set_description(
                    "Drag to move this beat, or use arrow keys. Escape cancels a drag.",
                );
                node.add_action(Action::Click);
                node.add_action(Action::ScrollIntoView);
            }
            Kind::Card { title, selected } => {
                node.set_label(title.as_str());
                node.set_selected(*selected);
                node.add_action(Action::Click);
                node.add_action(Action::ScrollIntoView);
            }
        }
    }
}
