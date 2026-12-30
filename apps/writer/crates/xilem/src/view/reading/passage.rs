//! A passage occupies the same manuscript row while its single draft is edited.
use super::*;
use crate::presentation::control_style::{ControlStyle, styled};
use crate::presentation::grid::Grid;
use crate::presentation::grid::{DESTINATION_GUTTER, GUTTER};
use crate::presentation::marks::{Dot, Marks, marked};
use crate::presentation::space;
use crate::presentation::{Page, Sheet, disclosure_width, overhang, route_name, route_toggle};
use crate::presentation::{control_inset, label_inset};
use crate::reading::{PassageNumber, ReplyNumber};
use crate::view::workspace::Layout;
use recite_core::STABLE_ID_FIELD_PREFIX;
use recite_writer_model::{Passage, PassageKind, RouteOwner};
use xilem::masonry::TextAlign;
use xilem::masonry::kurbo::Axis;
use xilem::masonry::layout::Dim;
use xilem::masonry::parley::style::OverflowWrap;
use xilem::masonry::properties::Dimensions;
use xilem::masonry::properties::LineBreaking;
use xilem::masonry::widgets;
use xilem::views::{FlexSpacer, Label, MainAxisAlignment, button};
mod choice;
mod continuation;
mod metadata;
#[cfg(test)]
mod tests;
pub(super) use choice::route_choice;
pub(super) use continuation::{RouteFace, absorbed, continuation_row, ends, joined};
pub(super) use metadata::route_to;
use metadata::{route, routes, with_id};

/// Space a row keeps under its text before the row gap.
const CAPTION_CLEARANCE: f64 = 4.;
/// The spacing between reply rows: the row's clearance and the text rhythm.
const ROUTE_REACH: f64 = CAPTION_CLEARANCE + space::TEXT;

/// The grid every manuscript row is set on.
pub(in crate::view) fn grid(state: &Writer) -> Grid {
    Layout::resolve(state).grid
}

/// Where the margin column ends in a row: the margin labels' right edge, where a hanging plus
/// ends too.
pub(in crate::view) fn margin_end(state: &Writer) -> f64 {
    grid(state).margin
}

/// What a row's margin column holds: a speaker, or a reply's number with "REPLIES" beside the
/// first. Labels sit right-aligned against the gutter; marks sit at the column's left edge.
pub(in crate::view) fn margin_label(
    state: &Writer,
    passage: &Passage,
    reply: Option<ReplyNumber>,
) -> (String, Option<ReplyNumber>) {
    match &passage.kind {
        PassageKind::Dialogue { speaker } => (
            speaker
                .as_deref()
                .map_or_else(String::new, |id| state.speaker_name(id).to_uppercase()),
            None,
        ),
        PassageKind::Choice { .. } => (
            if reply == Some(ReplyNumber::FIRST) {
                "REPLIES".into()
            } else {
                String::new()
            },
            reply,
        ),
    }
}

/// A speaker's name, wrapping between its words and inside a word only when that word alone is
/// wider than the room it has.
pub(in crate::view) fn wrapping<S: 'static>(
    name: Label,
) -> impl WidgetView<S, Widget = widgets::Label> + use<S> {
    name.overflow_wrap(OverflowWrap::Anywhere)
        .prop(LineBreaking::WordWrap)
}

/// The margin column's content for a row: right-aligned and baseline-aligned to the first line.
pub(in crate::view) fn margin<S: 'static>(
    state: &Writer,
    grid: &Grid,
    label: String,
    number: Option<ReplyNumber>,
) -> impl WidgetView<S> + use<S> {
    let page = Page::of(state);
    let width = if grid.margin > 0. {
        grid.margin
    } else {
        grid.measure
    };
    let speaker = number.is_none();
    flex_row((
        // A long speaker's name wraps between its words, set against the gutter, and breaks
        // inside a word only when that word alone is wider than the column. It wraps where the
        // speaker control's words do, with the room above and below it has on the control. A
        // line without a speaker keeps that box empty, so naming its speaker or choosing the
        // line moves no row.
        (speaker || !label.is_empty()).then(|| {
            let measure = if grid.margin > 0. && speaker {
                Dim::from(choice::speaker_measure(state, grid).px())
            } else {
                Dim::FitContent
            };
            let inset = if speaker {
                choice::speaker_inset(state)
            } else {
                0.
            };
            sized_box(
                wrapping(
                    Sheet::Label
                        .label(page, label)
                        .text_alignment(TextAlign::End),
                )
                .color(state.palette.accent)
                .dims(Dimensions::AUTO.with_width(measure)),
            )
            .padding(Padding::vertical(inset.px()))
        }),
        number.map(|number| {
            Sheet::Number
                .label(page, number.to_string())
                .color(state.palette.muted)
        }),
    ))
    // Set against the gutter by alignment, not a leading spacer, so the gap between "REPLIES"
    // and its number never pushes a column-wide label past the column.
    .main_axis_alignment(if grid.margin > 0. {
        MainAxisAlignment::End
    } else {
        MainAxisAlignment::Start
    })
    .cross_axis_alignment(CrossAxisAlignment::FirstBaseline)
    // Zoomed with the sheet, so "REPLIES" and its first number stay apart at 200%.
    .gap((space::UNIT * f64::from(page.zoom)).px())
    .width(width.px())
}

/// The marks a passage's row carries: the unsaved dot in the sheet's pad while its line holds the
/// draft. The line's own field shows which line is current, so a clean line carries no mark. Rows
/// nested `inset` into groups keep the dot beside the beat's own edge.
fn passage_marks(state: &Writer, grid: &Grid, active: bool, inset: f64) -> Marks {
    Marks::default().unsaved(
        &state.palette,
        active && state.session.model().has_draft(),
        Dot::galley(f64::from(Page::of(state).control()), grid.pad, inset, true),
    )
}

pub(super) fn row(
    state: &Writer,
    number: PassageNumber,
    passage: &Passage,
    reply: Option<ReplyNumber>,
    (width, continuation): (f64, Option<(&str, &str)>),
) -> impl WidgetView<Writer> + use<> {
    let page = Page::of(state);
    let grid = grid(state);
    // The beat's continuation, when it follows this line, is a route on the line's own row: the
    // control that changes it, even where it ends the conversation under its end mark.
    let continuation = continuation.map(|(beat, target)| {
        (
            (RouteOwner::Beat(beat.to_owned()), "continuation"),
            target.to_owned(),
        )
    });
    let wide = grid.margin > 0.;
    // Nested groups indent the row; the margin column and the gutters keep their widths.
    let destination = if reply.is_some() {
        grid.destination
    } else {
        0.
    };
    let column = destination > 0.;
    let measure = (width
        - grid.text()
        - if grid.destination > 0. {
            DESTINATION_GUTTER + grid.destination
        } else {
            0.
        })
    .max(120.);
    let (label, numbered) = margin_label(state, passage, reply);
    let size = Sheet::text(reply).size(page);
    let active = matches!(state.session.model().view(), View::Passage(id) if id == &passage.id);
    let speaking = active && matches!(passage.kind, PassageKind::Dialogue { .. });
    // A written reply always shows its destination control; a resting one only a route.
    let stacked_reply = !column
        && match &passage.kind {
            PassageKind::Choice { destination } => {
                active || destination.as_deref().is_some_and(|target| target != "END")
            }
            PassageKind::Dialogue { .. } => false,
        };
    flex_col((
        sized_box(marked(
            passage_marks(state, &grid, active, state.script_width() - width),
            flex_row((
                // Options, not one Either, so each keeps its own baselines in the row.
                speaking.then(|| {
                    with_id(
                        state,
                        &grid,
                        (passage, active),
                        choice::speaker(state, &grid, passage),
                    )
                }),
                (!speaking && (wide || !label.is_empty() || numbered.is_some())).then(|| {
                    with_id(
                        state,
                        &grid,
                        (passage, active),
                        margin(state, &grid, label, numbered),
                    )
                }),
                super::super::manuscript::passage_editor(state, passage, number, measure, size),
                column
                    .then(|| route(state, passage, active, destination))
                    .flatten()
                    .map(|route| hang_route(state, route)),
                column
                    .then(|| metadata::choice(state, passage, active, destination))
                    .flatten()
                    .map(|choice| hang_route(state, choice)),
                (grid.destination > 0.)
                    .then(|| continuation.clone())
                    .flatten()
                    .map(|(owner, target)| {
                        // Beside a speaker control the row's gutter is narrower by its inset.
                        sized_box(hang_route(
                            state,
                            route_choice(state, owner, Some(&target), grid.destination),
                        ))
                        .padding(Padding::left(
                            if speaking { label_inset() } else { 0. }.px(),
                        ))
                    }),
            ))
            .direction(if wide {
                Axis::Horizontal
            } else {
                Axis::Vertical
            })
            .cross_axis_alignment(if wide {
                CrossAxisAlignment::FirstBaseline
            } else {
                CrossAxisAlignment::Start
            })
            .gap(
                if wide && speaking {
                    GUTTER - label_inset()
                } else if wide {
                    GUTTER
                } else {
                    space::UNIT
                }
                .px(),
            ),
        ))
        // The row's clearance under its text, which a stacked reply's route takes instead.
        .padding(Padding::bottom(
            if stacked_reply { 0. } else { CAPTION_CLEARANCE }.px(),
        )),
        stacked_reply.then(|| {
            sized_box(routes(state, passage, active, width - grid.text()))
                .padding(Padding::left(grid.text().px()))
        }),
        // Where destinations wrap, the continuation sits under the line, where its words start.
        (grid.destination <= 0.)
            .then_some(continuation)
            .flatten()
            .map(|(owner, target)| {
                sized_box(route_choice(state, owner, Some(&target), grid.measure))
                    .padding(Padding::left(grid.text().px()))
            }),
        active
            .then(|| super::refusal::panel(state, measure))
            .flatten()
            .map(|notice| sized_box(notice).padding(Padding::left(grid.text().px()))),
        match &passage.kind {
            PassageKind::Choice {
                destination: Some(target),
            } => super::super::reference::destination(state, target, width),
            _ => None,
        },
    ))
    .cross_axis_alignment(CrossAxisAlignment::Start)
    .gap(space::UNIT.px())
    // Replies open as a group 24px below the dialogue; each further reply keeps the 12px rhythm.
    .padding(Padding::top(
        if reply == Some(ReplyNumber::FIRST) {
            space::TEXT
        } else {
            0.
        }
        .px(),
    ))
}

/// A route in the destination column: the button's own padding takes the rest of the gutter.
/// Its target reaches into the spacing between reply rows, so a target taller than the reply's
/// line sets the row no taller than the line; neighbouring targets meet but never overlap.
fn hang_route<V: WidgetView<Writer>>(state: &Writer, route: V) -> impl WidgetView<Writer> + use<V> {
    overhang(
        sized_box(route).padding(Padding::left(
            (DESTINATION_GUTTER - GUTTER - control_inset(state.ui_scale()))
                .max(0.)
                .px(),
        )),
        ROUTE_REACH,
    )
}
