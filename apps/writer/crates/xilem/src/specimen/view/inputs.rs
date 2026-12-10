//! Native text, radio and toggle controls retain their ordinary keyboard behavior.
use super::*;
use crate::presentation::segments::{segment, segments};
use crate::presentation::space;
use crate::presentation::tokens::size;
use crate::presentation::{Type, Typeset, search_field};
use xilem::{InsertNewline, masonry::properties::AccessibleLabel, view::text_input};

pub(super) fn inputs(state: &Specimen) -> impl WidgetView<Specimen> + use<> {
    let scale = state.scale();
    let palette = &state.theme.palette;
    let choices = [Workspace::Script, Workspace::Map, Workspace::Split].map(|workspace| {
        let caption = match workspace {
            Workspace::Script => "Script",
            Workspace::Map => "Map",
            Workspace::Split => "Split",
        };
        segment(
            scale,
            palette,
            caption,
            state.workspace == workspace,
            false,
            move |state: &mut Specimen| state.workspace = workspace,
        )
    });
    let destinations = ["Missing Courier", "Station History", "Goodbye"]
        .into_iter()
        .filter(|title| title.to_lowercase().contains(&state.query.to_lowercase()))
        .map(|title| {
            text_button(scale, title, move |state: &mut Specimen| {
                state.destination = title.into();
                state.message = format!("Destination selected: {title}.");
            })
        })
        .collect::<Vec<_>>();
    flex_col((
        label(scale, "Fields and selection").typeset(Type::Section, scale),
        segments(palette, choices),
        label(scale, "Find a destination"),
        flex_row((search_field(
            scale,
            palette.muted,
            false,
            Some(size::MEASURE),
            text_input(state.query.clone(), |state: &mut Specimen, text| {
                state.query = text
            })
            .placeholder("Scene title")
            .typeset(Type::Body, scale)
            .prop(AccessibleLabel::new("Find a destination")),
        ),)),
        label(scale, format!("Destination: {}", state.destination)),
        flex_col(destinations)
            .cross_axis_alignment(CrossAxisAlignment::Start)
            .gap(space::SIBLINGS.px()),
        label(scale, "Manuscript"),
        sized_box(
            text_input(state.manuscript.clone(), |state: &mut Specimen, text| {
                state.manuscript = text
            })
            .insert_newline(InsertNewline::OnEnter)
            .font("Literata")
            .text_size(20.)
            .prop(AccessibleLabel::new("Specimen manuscript")),
        )
        .dims((size::MEASURE.px(), 180.px())),
        print::text_toggle(
            scale,
            ("Reviewed translation", "Reviewed"),
            palette,
            (state.reviewed, false),
            |state: &mut Specimen| state.reviewed = !state.reviewed,
        ),
    ))
    .cross_axis_alignment(CrossAxisAlignment::Start)
    .gap(space::TEXT.px())
}
