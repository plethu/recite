//! Composed trial settings; only one bounded page of values and languages is mounted.
use super::*;
use crate::app::keyboard::ModalSurface;
use crate::presentation::control_style::{ControlStyle, styled};
use crate::presentation::group::{self, dialog};
use crate::presentation::slip::OFFSET;
use crate::presentation::space;
use crate::presentation::tokens::size;
use crate::presentation::{self, Icon};
use crate::presentation::{Type, Typeset};
use crate::presentation::{fit_content, placed};
use recite_writer_app::trial::InputsAnchor;
use recite_writer_session::messages::{MsgId, text};
use xilem::masonry::theme;
use xilem::view::portal;
use xilem::{masonry::properties, view::checkbox};

mod language;
mod values;

/// Room each side of the slip's scrolling fields for a focused control's ring, which the slip's
/// own padding gives up so the fields keep their place under the heading.
const RING_ROOM: f64 = size::FOCUS_OUTLINE + 3.;
/// The scrolling fields' overlay scrollbar, which runs in the slip's right margin; the fields
/// keep their ring room clear of it so a focused field's ring is never under the thumb.
const SCROLLBAR: f64 = theme::SCROLLBAR_WIDTH + 2. * theme::SCROLLBAR_PAD;

/// The Configure preview slip: the next run's inputs on floating paper. It hangs under the preview's
/// head, over the transcript, while one whole value fits below; otherwise it lies over the head.
/// Until the host has measured the head it lies over it, and until it has measured Configure… it
/// sits at the paper's right edge. Its first
/// control takes focus as it opens, Tab stays inside, and closing returns focus to its opener.
pub(super) fn slip(state: &Writer, grid: &Grid) -> Box<xilem::AnyWidgetView<Writer>> {
    let scale = state.ui_scale();
    let width = (size::SLIP_WIDTH * f64::from(scale)).min(state.content_width() - OFFSET);
    // Inside the paper's 1px edges, with room for the slip's stock to show.
    let last = (grid.width - 2. - width - OFFSET).max(0.);
    let anchor = state.trial.settings.anchor;
    let left = anchor
        .and_then(|anchor| anchor.x)
        .map_or(last, |x| f64::from(x).min(last));
    let hang = hang(anchor, scale);
    let top = hang.unwrap_or(space::SIBLINGS);
    // Lying over the head, the slip hides the head's Restart, so it carries the same action.
    let over_head = hang.is_none();
    let inner = width - 2. - space::KINDS - SCROLLBAR - RING_ROOM;
    let disabled = state.phase() != Phase::Writing || state.session.read_only();
    // The slip hugs its fields up to the room below its top, keeping its stock offset inside the
    // paper, and scrolls inside past that. Its placement box leaves the head beside it pressable.
    placed(
        Padding {
            top: top.px(),
            left: left.px(),
            right: OFFSET.px(),
            bottom: OFFSET.px(),
        },
        presentation::slip::slip(
            &state.palette,
            fit_content(
                sized_box(dialog(
                    "Configure preview",
                    flex_col((
                        flex_row((
                            label(scale, "Configure preview")
                                .typeset(Type::Section, scale)
                                .flex(1.),
                            over_head.then(|| {
                                super::controls::submission(state, super::controls::Host::Slip)
                            }),
                            print::icon_action(
                                scale,
                                "Done with preview inputs",
                                Icon::Close,
                                &state.palette,
                                false,
                                Writer::close_trial_inputs,
                            ),
                        ))
                        .cross_axis_alignment(CrossAxisAlignment::Center)
                        .gap(space::SIBLINGS.px())
                        .padding(Padding {
                            left: RING_ROOM.px(),
                            right: space::KINDS.px(),
                            ..Padding::ZERO
                        }),
                        pane(
                            "Preview inputs",
                            portal(editor(state, (disabled, over_head), inner))
                                .constrain_horizontal(true),
                        )
                        .flex(1.),
                    ))
                    .cross_axis_alignment(CrossAxisAlignment::Stretch)
                    .gap(space::TEXT.px()),
                ))
                .width(width.px())
                .padding(Padding {
                    top: space::KINDS.px(),
                    bottom: space::KINDS.px(),
                    left: (space::KINDS - RING_ROOM).px(),
                    right: 0.px(),
                })
                .prop(ModalSurface(true)),
            ),
        ),
    )
    .boxed()
}

/// The least height the slip needs to show one whole value with its label and hint: its padding,
/// border and heading row, the help line, one value group, and room for a focused field's ring.
fn floor(scale: f32) -> f64 {
    let s = f64::from(scale);
    let line = f64::from(Type::Body.metrics().1) * s;
    let group = line + space::SIBLINGS + size::ROW * s + space::SIBLINGS + line;
    2. * space::KINDS
        + 2.
        + size::ICON_TARGET * s
        + space::TEXT
        + line
        + space::GROUPS
        + group
        + 2. * RING_ROOM
}

/// Where the slip hangs under the head, when the room below holds `floor`. Otherwise it lies
/// over the head, just under the paper's top edge; until the host has measured the head it lies
/// over it too.
fn hang(anchor: Option<InputsAnchor>, scale: f32) -> Option<f64> {
    anchor
        .filter(|anchor| {
            f64::from(anchor.height.saturating_sub(anchor.head)) >= floor(scale) + OFFSET
        })
        .map(|anchor| f64::from(anchor.head))
}

/// The inputs under the slip's heading. `over_head` says the slip covers the head, whose status
/// line it then carries while preparation is under way.
fn editor(
    state: &Writer,
    (disabled, over_head): (bool, bool),
    width: f64,
) -> impl WidgetView<Writer> + use<> {
    let scale = state.ui_scale();
    // One line: what a change here applies to. Lying over the head, the slip carries how the run it
    // started is going or how it ended in the same place, which the head would otherwise show
    // unseen, so the fields below move as little as they can.
    let run = over_head.then(|| run_line(state, width)).flatten();
    let help = run
        .is_none()
        .then(|| paragraph(scale, help_text(&state.trial.settings.review), width));
    let drafts = styled(
        ControlStyle::Flush,
        checkbox(
            text(MsgId::WriterIncludeDrafts),
            state.trial.settings.include_drafts,
            |state: &mut Writer, value| state.trial.settings.include_drafts = value,
        )
        .typeset(Type::Body, scale)
        .disabled(disabled),
    );
    // Groups sit one group gap apart; a label sits one unit above its field.
    flex_col((
        help,
        run,
        language::selector(state, disabled, width),
        flex_col((
            label(scale, "Preview wording"),
            wording(state, disabled, width),
        ))
        .cross_axis_alignment(CrossAxisAlignment::Start)
        .gap(space::UNIT.px()),
        drafts,
        // Without interpolations there is no values group, nor its gap.
        (!state
            .session
            .model()
            .document()
            .preview_bindings()
            .is_empty())
        .then(|| values::values(state, disabled, width)),
    ))
    .cross_axis_alignment(CrossAxisAlignment::Start)
    .gap(space::GROUPS.px())
    .padding(Padding {
        left: RING_ROOM.px(),
        right: (SCROLLBAR + RING_ROOM).px(),
        ..Padding::ZERO
    })
}

fn wording(state: &Writer, disabled: bool, width: f64) -> impl WidgetView<Writer> + use<> {
    sized_box(
        text_input(
            state.trial.settings.variant.clone(),
            |state: &mut Writer, value| {
                state.trial.settings.variant = value;
            },
        )
        // Empty previews the default wording; the placeholder says so to every reader, since the
        // accessibility node carries it beside the name.
        .placeholder("Default")
        .typeset(Type::Body, state.ui_scale())
        .disabled(disabled)
        .prop(properties::AccessibleLabel::new("Preview wording")),
    )
    .width(width.px())
}

/// What a change here applies to, and, when the slip opened to review a run's inputs, what was
/// found.
fn help_text(review: &Review) -> &'static str {
    match review {
        Review::Diagnostic => "Values were valid when checked. Changes apply to the next run.",
        // The slip may lie over the head's failure panel, so it says why it opened.
        Review::Value { .. } => {
            "The preview stopped at the marked value. Changes apply to the next run."
        }
        _ => "Changes apply to the next run; this one keeps its inputs.",
    }
}

/// The run's state as the head would report it, while the slip covers the head: preparing, with
/// Cancel preparation beside it, or how it ended, with the head's way on: Review current inputs
/// after a refused value, Return to unfinished edit when there is one. A polite status, so a run started from the slip reports its outcome where it was started.
fn run_line(state: &Writer, width: f64) -> Option<impl WidgetView<Writer> + use<>> {
    let scale = state.ui_scale();
    let preparing = state.trial.busy() || state.navigation.applying_preview();
    let message = if preparing {
        state
            .trial_status()
            .unwrap_or(state.trial_submission().name)
            .to_owned()
    } else {
        let feedback = state.trial_feedback()?;
        match state.trial.settings.review {
            // Reviewing the run's inputs says what was found, the more specific of the two.
            Review::Diagnostic | Review::Value { .. } => {
                help_text(&state.trial.settings.review).to_owned()
            }
            _ => feedback.to_owned(),
        }
    };
    let closing = state.phase() != Phase::Writing || state.session.read_only();
    Some(group::status(
        message.clone(),
        flex_col((
            paragraph(scale, message, width),
            super::controls::cancel(state, super::controls::Host::Slip),
            (!preparing && state.trial.failed()).then(|| {
                text_button(scale, "Review current inputs", Writer::review_trial_inputs)
                    .disabled(closing)
            }),
            (!preparing && state.unfinished_trial_edit().is_some()).then(|| {
                text_button(
                    scale,
                    "Return to unfinished edit",
                    Writer::return_to_trial_edit,
                )
                .disabled(closing)
            }),
        ))
        .cross_axis_alignment(CrossAxisAlignment::Start)
        .gap(space::SIBLINGS.px()),
    ))
}

/// The slip is open and lies over the head, hiding it.
pub(super) fn covers_head(state: &Writer) -> bool {
    state.configuring_trial() && hang(state.trial.settings.anchor, state.ui_scale()).is_none()
}
#[cfg(test)]
mod tests;
