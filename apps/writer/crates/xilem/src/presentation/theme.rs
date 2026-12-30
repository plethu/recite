//! Toolkit property defaults retain authored colours through native control states.
mod states;
#[cfg(test)]
mod tests;

use super::number::NumberField;
use super::*;
use xilem::masonry::theme;
use xilem::masonry::{
    core::{DefaultProperties, PropertySet, PropertyStack, Selector, Widget},
    layout::AsUnit,
    properties::{
        AccessibleLabel, Background, BorderColor, BorderWidth, BoxShadow, CaretColor,
        CheckmarkColor, CheckmarkSize, CheckmarkStrokeWidth, ContentColor, CornerRadius, Padding,
        PlaceholderColor, ScrollThumbColor, SelectionColor,
    },
    widgets::{Button, Checkbox, Label, Prose, RadioButton, ScrollBar, TextArea, TextInput},
};

pub(super) fn properties(p: &Palette<Color>, scale: f32) -> DefaultProperties {
    let mut properties = theme::default_property_set();
    text::<Label>(&mut properties, p);
    text::<TextArea<true>>(&mut properties, p);
    text::<TextArea<false>>(&mut properties, p);
    // Prose copies its own colours into its text area, overriding the text-area defaults.
    text::<Prose>(&mut properties, p);
    // Writer's own shaped text (map excerpts, abbreviations) otherwise falls back to black.
    text::<ShapedText>(&mut properties, p);
    control::<Button>(&mut properties, p, scale, states::pressable::<Button>);
    control::<RadioButton>(&mut properties, p, scale, states::choosable::<RadioButton>);
    control::<TextInput>(&mut properties, p, scale, states::field::<TextInput>);
    control::<NumberField>(&mut properties, p, scale, states::number::<NumberField>);
    control::<Checkbox>(&mut properties, p, scale, states::check::<Checkbox>);
    properties.insert::<Checkbox, _>(CheckmarkColor { color: p.accent });
    properties.insert::<RadioButton, _>(CheckmarkColor { color: p.accent });
    indicators::<Checkbox>(&mut properties, scale);
    indicators::<RadioButton>(&mut properties, scale);
    // Placeholders are hints on a tonal well, where only muted text holds 4.5:1.
    properties.insert::<TextInput, _>(PlaceholderColor::new(p.muted));
    properties.insert::<TextInput, _>(CaretColor { color: p.ink });
    properties.insert::<TextInput, _>(SelectionColor { color: p.selection });
    properties.insert::<TextArea<true>, _>(CaretColor { color: p.ink });
    properties.insert::<TextArea<true>, _>(SelectionColor { color: p.selection });
    properties.insert::<TextArea<false>, _>(SelectionColor { color: p.selection });
    properties.insert::<Prose, _>(SelectionColor { color: p.selection });
    properties.insert::<Prose, _>(CaretColor { color: p.ink });
    // The thumb is a control boundary: 3:1 on the desk and every paper, never white on dark.
    properties.insert::<ScrollBar, _>(ScrollThumbColor {
        fill: p.boundary,
        edge: p.boundary,
    });
    properties.insert::<ScrollBar, _>(AccessibleLabel::new("Scroll pane"));
    let mut scrollbar = PropertyStack::new();
    scrollbar.push_layer(
        Selector::new().with_focused(true),
        PropertySet::new()
            .with(Background::Color(p.accent))
            .with(ScrollThumbColor {
                fill: p.on_accent,
                edge: p.on_accent,
            }),
    );
    properties.insert_stack::<ScrollBar>(scrollbar);
    properties
}
fn indicators<W: Widget>(properties: &mut DefaultProperties, scale: f32) {
    let scale = f64::from(scale);
    properties.insert::<W, _>(CheckmarkSize {
        side: (theme::BASIC_WIDGET_HEIGHT.get() * scale).px(),
        gap: (theme::WIDGET_CONTROL_COMPONENT_PADDING.get() * scale).px(),
    });
    properties.insert::<W, _>(CheckmarkStrokeWidth { width: scale });
    properties.insert::<W, _>(BorderWidth { width: scale.px() });
}
fn text<W: Widget>(properties: &mut DefaultProperties, p: &Palette<Color>) {
    properties.insert::<W, _>(ContentColor::new(p.ink));
    let mut stack = PropertyStack::new();
    stack.push_layer(
        Selector::new().with_disabled(true),
        ContentColor::new(p.muted),
    );
    properties.insert_stack::<W>(stack);
}
fn control<W: Widget>(
    properties: &mut DefaultProperties,
    p: &Palette<Color>,
    scale: f32,
    states: fn(&mut DefaultProperties, &Palette<Color>, f64),
) {
    let scale = f64::from(scale);
    properties.insert::<W, _>(Background::Color(p.inset));
    properties.insert::<W, _>(BorderColor { color: p.boundary });
    properties.insert::<W, _>(BorderWidth { width: 1.px() });
    properties.insert::<W, _>(CornerRadius { radius: 2.px() });
    properties.insert::<W, _>(Padding::from_vh((6. * scale).px(), (12. * scale).px()));
    states(properties, p, scale);
}
