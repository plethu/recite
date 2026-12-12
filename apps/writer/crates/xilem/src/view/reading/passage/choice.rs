//! The passage being written offers its choice on the label itself: a line's speaker in the
//! margin, a reply's destination in its column. Pressing the label hangs the choice's slip from
//! it, and the label reports itself expanded while the slip is open. Both keep the resting
//! labels' faces and places, so choosing a passage moves nothing.
use super::*;
use crate::app::keyboard::PickerAnchor;
use crate::presentation::{Type, chooser, disclosure_width, hang_before, label_inset, material};
use recite_writer_app::Opener;
use recite_writer_model::RouteOwner;
use xilem::accessibility::Accessibility;
use xilem::masonry::layout::Dim;
use xilem::masonry::parley::style::{FontWeight, OverflowWrap};
use xilem::masonry::properties::Dimensions;
use xilem::view::MainAxisAlignment;

/// What the margin shows for a line with no speaker while it is written: a muted caption that no
/// one reads as a name. The control itself is named "Choose a speaker…".
const NO_SPEAKER: &str = "No speaker";
/// What a reply's destination column shows while it is written and leads nowhere.
const NO_DESTINATION: &str = "No destination";

fn closed(state: &Writer) -> bool {
    state.phase() != Phase::Writing
        || state.session.read_only()
        || state.navigation.busy()
        || state.work.busy()
}

/// The chevron's scale: no taller than the label's line, so the label keeps its place in the row.
fn chevron(state: &Writer) -> f32 {
    0.75 * Sheet::Label.size(Page::of(state)) / Type::Control.metrics().0
}

/// How far the speaker control hangs before the margin column: its padding and chevron, or as
/// much of them as the paper's pad holds. Whole pixels, so the control's words land on the pixel
/// grid where a resting label's do.
fn speaker_hang(state: &Writer, grid: &Grid) -> f64 {
    (label_inset() + disclosure_width(chevron(state)))
        .round()
        .min(grid.pad)
}

/// How far a speaker's name sits inside its box above and below, resting or being chosen: as far
/// as one line of it sits inside the speaker control's least target. A wrapped name keeps that
/// room on the control's plate and inside its focus ring, and a resting one keeps it too, so
/// choosing a line moves nothing. Whole pixels, so the words stay on the pixel grid.
pub(in crate::view) fn speaker_inset(state: &Writer) -> f64 {
    let page = Page::of(state);
    // Sheet labels keep body text's proportional leading.
    let (size, leading) = Type::Body.metrics();
    let line = f64::from(Sheet::Label.size(page) * leading / size);
    ((page.target() - line) / 2.).floor().max(0.)
}

/// How wide a speaker's name sets in the margin column, resting or being chosen: the whole
/// column, less whatever of the control's hang the paper's pad cannot hold. Resting labels and
/// the control's words share it, so choosing a line never re-wraps its speaker.
pub(in crate::view) fn speaker_measure(state: &Writer, grid: &Grid) -> f64 {
    grid.margin + speaker_hang(state, grid) - label_inset() - disclosure_width(chevron(state))
}

/// The margin column of the line being written: its speaker label is the control that opens
/// the speaker choice. Where the margin is a column, the control counts [`label_inset`] wider
/// than it, and the row's gutter that much narrower; its chevron and leading padding hang into
/// the paper's pad.
pub(super) fn speaker(
    state: &Writer,
    grid: &Grid,
    passage: &Passage,
) -> impl WidgetView<Writer> + use<> {
    let speaker = match &passage.kind {
        PassageKind::Dialogue { speaker } => speaker
            .as_deref()
            .map(|id| state.speaker_name(id).to_owned()),
        PassageKind::Choice { .. } => None,
    };
    let wide = grid.margin > 0.;
    let inset = label_inset();
    // A line without a speaker says so in a muted caption, set plainly rather than as a name.
    let label = match speaker.as_deref() {
        Some(speaker) => Sheet::Label.label(Page::of(state), speaker.to_uppercase()),
        None => Sheet::Label
            .label(Page::of(state), NO_SPEAKER)
            .weight(FontWeight::NORMAL)
            .letter_spacing(0.),
    };
    let name = speaker.as_deref().map_or_else(
        || "Choose a speaker…".to_owned(),
        |speaker| format!("Change speaker, {speaker}…"),
    );
    let color = if speaker.is_some() {
        state.palette.accent
    } else {
        state.palette.muted
    };
    let label = chooser(
        chevron(state),
        color,
        label
            .text_alignment(TextAlign::End)
            .overflow_wrap(OverflowWrap::Anywhere)
            .color(color)
            .prop(LineBreaking::WordWrap),
    );
    // The label centred in at least the least target, growing with a wrapped name, and across
    // the column with its words set against the gutter like a resting label's. The strut comes
    // after the label, so the row aligns the control by the label's baseline.
    let strut = sized_box(flex_row(()))
        .width(0.px())
        .height(Page::of(state).target().px());
    let face = flex_row((
        flex_col((label,))
            .main_axis_alignment(MainAxisAlignment::Center)
            .cross_axis_alignment(CrossAxisAlignment::End)
            .padding(Padding::vertical(speaker_inset(state).px()))
            .flex(1.),
        strut,
    ))
    .cross_axis_alignment(CrossAxisAlignment::Center)
    .gap(0.px())
    .dims(Dimensions::AUTO.with_width(if wide {
        Dim::from((speaker_measure(state, grid) + disclosure_width(chevron(state))).px())
    } else {
        Dim::FitContent
    }));
    // Where the margin is a column, the chevron and the control's padding hang before it, so
    // the words set as a resting label's do.
    let hang = if wide { speaker_hang(state, grid) } else { 0. };
    let id = passage.id.clone();
    let opener = Opener::Speaker(id.clone());
    flex_row((
        FlexSpacer::Flex(if wide { 1. } else { 0. }),
        hang_before(
            material::focus_ring(
                Some(state.palette.accent),
                styled(
                    ControlStyle::Label,
                    button(face, move |state: &mut Writer| {
                        state.choose_speaker(id.clone())
                    })
                    .expanded(state.choosing(&opener))
                    .disabled(closed(state))
                    .prop(PickerAnchor(true))
                    .accessible_label(name),
                ),
            ),
            hang,
        ),
    ))
    .cross_axis_alignment(CrossAxisAlignment::FirstBaseline)
    .gap(0.px())
    // The control's padding hangs into the gutter, so its words keep the label's place.
    .width(
        if wide {
            grid.margin + inset
        } else {
            grid.measure
        }
        .px(),
    )
}

/// The destination of the reply being written, in its route's face: the control that opens the
/// destination choice. A reply that ends the conversation or leads nowhere says so.
pub(super) fn destination(
    state: &Writer,
    passage: &Passage,
    width: f64,
) -> impl WidgetView<Writer> + use<> {
    let destination = match &passage.kind {
        PassageKind::Choice { destination } => destination.as_deref(),
        PassageKind::Dialogue { .. } => None,
    };
    route_choice(
        state,
        (RouteOwner::Reply(passage.id.clone()), "destination"),
        destination,
        width,
    )
}

/// A route that is its own control: `destination` in the route's face, and pressing it hangs the
/// choice of where `owner` leads from it, reporting itself expanded while that slip is open. Its
/// name says what it changes, `noun`, and where it leads now.
pub(in crate::view::reading) fn route_choice(
    state: &Writer,
    (owner, noun): (RouteOwner, &str),
    destination: Option<&str>,
    width: f64,
) -> impl WidgetView<Writer> + use<> {
    let (text, name, color) = match destination {
        Some("END") => (
            "End conversation".to_owned(),
            format!("Change {noun}, End conversation…"),
            state.palette.teal_text,
        ),
        Some(target) => (
            target.to_string(),
            format!("Change {noun}, {target}…"),
            state.palette.teal_text,
        ),
        None => (
            NO_DESTINATION.to_owned(),
            format!("Choose a {noun}…"),
            state.palette.muted,
        ),
    };
    let size = Sheet::Destination.size(Page::of(state));
    // The arrow is drawn for Control text; it scales to the destination's size.
    let glyph = size / Type::Control.metrics().0;
    let opener = Opener::Destination(owner.clone());
    sized_box(styled(
        ControlStyle::Action,
        button(
            route_toggle(
                (glyph, state.ui_scale()),
                false,
                color,
                size,
                Sheet::Destination
                    .label(Page::of(state), text)
                    .prop(LineBreaking::WordWrap)
                    .width(
                        (width - 2. * control_inset(state.ui_scale()) - disclosure_width(glyph))
                            .max(24.)
                            .px(),
                    )
                    .color(color),
            ),
            move |state: &mut Writer| state.choose_destination(owner.clone()),
        )
        .expanded(state.choosing(&opener))
        .disabled(closed(state))
        .background_color(state.palette.surface)
        .prop(PickerAnchor(true))
        .accessible_label(name),
    ))
    .width(width.px())
}
