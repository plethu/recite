//! The preview sheet's head: the title in Display with the run's captured context as its caption,
//! the run's actions, and the close icon back to writing. It stays put above the transcript.
use super::*;
use crate::app::keyboard::ReturnFocus;
use crate::app::keyboard::SlipAnchor;
use crate::app::keyboard::SlipHead;
use crate::presentation::control_style::ControlStyle;
use crate::presentation::group::covered;
use crate::presentation::sheet_head::{Close, Layout, sheet_head};
use xilem::masonry::core::ArcStr;
use xilem::masonry::kurbo::Axis;

/// The head width at 100% below which the run's actions, up to six, leave the title's row.
const HEAD_ROW: f64 = 900.;
/// The head width at 100% below which the views of the run leave the run's row under the title:
/// a preparing run's actions, then Configure…, Context and Trace.
const ACTIONS_ROW: f64 = 663.;
/// The head width at 100% below which Cancel preparation leaves the run's row: a preparing run's
/// actions, the widest that row holds.
const RUN_ROW: f64 = 402.;

/// How the run's actions sit beside or under the title, by the head's width.
#[derive(Clone, Copy, PartialEq)]
enum Rows {
    /// Beside the title, in one row.
    Beside,
    /// Under the title, in one row.
    Under,
    /// Under the title, the run's own actions and the views of it in a row each.
    Stacked,
    /// Stacked, and Cancel preparation in a row of its own after both, so no action moves when
    /// it comes and goes.
    Apart,
}

/// Boxed, as the slip is, so the preview sheet's view stays within a debug build's stack.
pub(super) fn header(state: &Writer, grid: &Grid) -> Box<xilem::AnyWidgetView<Writer>> {
    let scale = state.ui_scale();
    let width = grid.width - 2. * grid.pad - grid.text();
    let caption = state
        .session
        .model()
        .preview_provenance()
        .map(|snapshot| ArcStr::from(snapshot.summary.clone()))
        // Before a run, its status: the head keeps a caption in every state, so the
        // actions never move as a run starts.
        .or_else(|| super::status(state).map(ArcStr::from));
    let rows = if width >= HEAD_ROW * f64::from(scale) {
        Rows::Beside
    } else if width >= ACTIONS_ROW * f64::from(scale) {
        Rows::Under
    } else if width >= RUN_ROW * f64::from(scale) {
        Rows::Stacked
    } else {
        Rows::Apart
    };
    let head = sized_box(
        flex_col((
            sheet_head(
                Layout {
                    scale,
                    stacked: rows != Rows::Beside,
                },
                &state.palette,
                ("Preview", caption, (actions(state, rows),)),
                Close {
                    name: "Return to writing",
                    disabled: state.phase() != Phase::Writing,
                    action: Writer::return_from_trial,
                    link: Writer::copy_link,
                },
            ),
            context::details(state, width),
            feedback::panel(state, width),
        ))
        .cross_axis_alignment(CrossAxisAlignment::Stretch)
        .gap(space::SIBLINGS.px()),
    )
    .padding(Padding {
        top: if grid.sheet {
            space::REGIONS
        } else {
            space::KINDS
        }
        .px(),
        bottom: space::SIBLINGS.px(),
        left: (grid.pad + grid.text()).px(),
        right: grid.pad.px(),
    })
    .prop(SlipHead(true));
    // Under the slip, the head's actions are the slip's to offer.
    covered(super::inputs::covers_head(state), head).boxed()
}

/// The run's actions. Continue is the one Primary while the run can go on; otherwise starting
/// or restarting is, unless the run waits on a reply or answer, when no action outranks those.
/// When one row under the title can't hold them, the run's own actions and the views of it take
/// a row each, so the longer captions of a preparing run stay on the paper at 200% and in the
/// smallest window.
fn actions(state: &Writer, rows: Rows) -> impl WidgetView<Writer> + use<> {
    let apart = rows == Rows::Apart;
    let one_row = matches!(rows, Rows::Beside | Rows::Under);
    // One flex that only changes direction, so crossing a width keeps every action's widget, and
    // with it focus.
    flex_col((
        run_actions(state, !apart),
        view_actions(state),
        apart.then(|| cancel(state, Host::Head)).flatten(),
    ))
    .direction(if one_row {
        Axis::Horizontal
    } else {
        Axis::Vertical
    })
    .cross_axis_alignment(if one_row {
        CrossAxisAlignment::Center
    } else {
        CrossAxisAlignment::Start
    })
    .gap(space::SIBLINGS.px())
}

/// Continuing, starting or restarting, and, `with_cancel`, cancelling a run that prepares.
fn run_actions(state: &Writer, with_cancel: bool) -> impl WidgetView<Writer> + use<> {
    let scale = state.ui_scale();
    let closing = state.phase() != Phase::Writing || state.session.read_only();
    let continuing = state.trial_continues();
    flex_row((
        // Always in the row, unavailable while the run cannot go on, so no action moves as a run
        // starts, waits on a reply or ends. After a step that leaves it unavailable, focus moves
        // to the next reply.
        {
            print::primary_returning(
                scale,
                // The sheet's own head says preview; the name keeps it for assistive technology.
                print::Title::named("Continue", "Continue preview"),
                &state.palette,
                (closing || !continuing, true),
                |state: &mut Writer| {
                    let result = state.session.advance_preview(None);
                    state.report_trial_step(result);
                },
            )
        },
        submission(state, Host::Head),
        with_cancel.then(|| cancel(state, Host::Head)).flatten(),
    ))
    .cross_axis_alignment(CrossAxisAlignment::Center)
    .gap(space::SIBLINGS.px())
}

/// The run's inputs, captured context and trace, each opening beside or under the head.
fn view_actions(state: &Writer) -> impl WidgetView<Writer> + use<> {
    let scale = state.ui_scale();
    let closing = state.phase() != Phase::Writing || state.session.read_only();
    // A read-only project can still try its scenes with other inputs.
    let configure_disabled = state.phase() != Phase::Writing;
    flex_row((
        // Its slip hangs from under it while open, and it reports that, as Context and Trace
        // beside it report theirs; pressing it again puts the slip away.
        sized_box(print::action_disclosing(
            scale,
            ("Configure…", "Configure preview"),
            (state.configuring_trial(), configure_disabled),
            |state: &mut Writer| {
                if state.configuring_trial() {
                    state.close_trial_inputs();
                } else {
                    state.configure_trial();
                }
            },
        ))
        .prop(SlipAnchor(state.configuring_trial())),
        context::toggle(state),
        trace::toggle(state, closing),
    ))
    .cross_axis_alignment(CrossAxisAlignment::Center)
    .gap(space::SIBLINGS.px())
}

/// Where the run's start action sits: the preview's head, or the Configure preview slip while it
/// lies over the head and hides the head's.
#[derive(Clone, Copy, PartialEq)]
pub(super) enum Host {
    Head,
    Slip,
}

/// Starting, restarting or applying an edit first, with the same name and state in the head and,
/// while the slip lies over the head, the slip's heading row. The slip sets it on the tonal plate
/// so it reads as an action beside its heading, and marks it to take focus back when Cancel
/// preparation goes.
pub(super) fn submission(state: &Writer, host: Host) -> impl WidgetView<Writer> + use<> {
    let action = state.trial_submission();
    let slip = host == Host::Slip;
    print::emphasised_returning(
        state.ui_scale(),
        print::Title::named(action.face, action.name),
        &state.palette,
        (
            action.leads,
            if slip {
                ControlStyle::Tonal
            } else {
                ControlStyle::Action
            },
        ),
        (!action.available, slip),
        Writer::submit_trial,
    )
}

/// Cancel preparation while a run prepares or an edit applies. In the slip it sits on the status
/// line beside the sentence it answers, as Cancel build does, and takes focus when the pressed
/// action becomes unavailable.
pub(super) fn cancel(state: &Writer, host: Host) -> Option<impl WidgetView<Writer> + use<>> {
    let applying = state.navigation.applying_preview();
    let closing = state.phase() != Phase::Writing || state.session.read_only();
    (state.trial.busy() || applying).then(|| {
        text_button(
            state.ui_scale(),
            "Cancel preparation",
            Writer::cancel_trial_preparation,
        )
        .disabled(closing || (!applying && !state.trial.can_cancel()))
        .prop(ReturnFocus(host == Host::Slip))
    })
}
