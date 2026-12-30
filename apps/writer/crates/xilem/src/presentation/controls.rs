//! Native view constructors make UI text scale explicit at the rendering boundary.
use xilem::accessibility::Accessibility;
use xilem::{
    WidgetView,
    core::MessageResult,
    masonry::core::ArcStr,
    masonry::widgets::Portal as PortalWidget,
    views::{self, Button, Label, PointerButton, Portal, Prose},
};
use xilem::{
    masonry::{layout::AsUnit, parley::LineHeight},
    style::Style,
};

/// Names `portal` and takes it out of the Tab order: Tab reaches the controls inside, whose
/// unhandled page and arrow keys still scroll it, and its scrollbars stay focusable.
pub(crate) fn pane<State: 'static, Action: 'static, V: WidgetView<State, Action>>(
    name: &'static str,
    portal: Portal<V, State, Action>,
) -> impl WidgetView<State, Action, Widget = PortalWidget<V::Widget>> + use<State, Action, V> {
    portal.focusable(false).accessible_label(name)
}

/// Body text: Plex Sans 14/20. A size override keeps the same proportional leading.
pub(crate) fn label(scale: f32, text: impl Into<ArcStr>) -> Label {
    let (size, line) = super::tokens::Type::Body.metrics();
    views::label(text)
        .font(super::print::font(
            recite_writer_session::typography::FONT_UI,
        ))
        .text_size(size * scale)
        .line_height(LineHeight::FontSizeRelative(line / size))
}
pub(crate) fn prose<State: 'static, Action: 'static>(
    scale: f32,
    text: impl Into<ArcStr>,
) -> Prose<State, Action> {
    let body = super::tokens::Type::Body;
    views::prose(text)
        .font(super::print::font(body.families()))
        .text_size(body.size(scale))
}
pub(crate) fn paragraph<State: 'static, Action: 'static>(
    scale: f32,
    text: impl Into<ArcStr>,
    width: f64,
) -> impl WidgetView<State, Action> {
    set_to(prose(scale, text), width)
}
/// The script's own words in the Quote role, as selectable as any paragraph.
pub(crate) fn quoted<State: 'static, Action: 'static>(
    scale: f32,
    text: impl Into<ArcStr>,
    width: f64,
) -> impl WidgetView<State, Action> {
    set_to(
        super::tokens::Typeset::typeset(prose(scale, text), super::tokens::Type::Quote, scale),
        width,
    )
}
fn set_to<State: 'static, Action: 'static>(
    prose: Prose<State, Action>,
    width: f64,
) -> impl WidgetView<State, Action> {
    // A row resolves the reading width before measuring wrapped text height.
    // A column otherwise supplies its full width to the pinned Flex measurer.
    views::flex_row((prose.width(width.px()),))
}
pub(crate) fn text_button<State: 'static>(
    scale: f32,
    text: impl Into<ArcStr>,
    callback: impl Fn(&mut State) + Send + Sync + 'static,
) -> Button<
    State,
    (),
    impl Fn(&mut State, Option<PointerButton>) -> MessageResult<()> + Send + Sync + 'static,
    Label,
> {
    views::button(super::tokens::Type::Control.label(scale, text), callback)
}

#[cfg(test)]
mod tests;
