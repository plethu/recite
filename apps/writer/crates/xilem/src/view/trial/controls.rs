//! The preview sheet's head: the title in Display with the run's captured context as its caption,
//! the run's actions, and the close icon back to writing. It stays put above the transcript.
use super::*;
use crate::app::keyboard::ReturnFocus;
use crate::app::keyboard::SlipAnchor;
use crate::app::keyboard::SlipHead;
use crate::presentation::control_style::ControlStyle;
use crate::presentation::control_style::styled;
use crate::presentation::sheet_head::{Close, Layout, sheet_head};
use xilem::core::one_of::Either;
use xilem::masonry::core::ArcStr;

/// The head width at 100% below which the run's actions, up to six, leave the title's row.
const HEAD_ROW: f64 = 900.;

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
    sized_box(
        flex_col((
            sheet_head(
                Layout {
                    scale,
                    // Narrower than this, the run's actions take a row under the title.
                    stacked: width < HEAD_ROW * f64::from(scale),
                },
                &state.palette,
                ("Preview", caption, (actions(state),)),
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
    .prop(SlipHead(true))
    .boxed()
}

/// Whether the run waits only for the writer to go on: no replies, question or effect pending.
fn can_continue(page: &PreviewPage) -> bool {
    page.choices.is_empty()
        && !page.ended
        && page.condition.is_none()
        && page.waiting_effect.is_none()
}

/// Whether the run can go on now, and whether it waits on a reply or answer.
fn run_state(state: &Writer) -> (bool, bool) {
    let page = state
        .session
        .model()
        .preview_page()
        .filter(|_| state.trial.visible);
    let continuing = page.is_some_and(can_continue)
        && state.unfinished_trial_edit().is_none()
        && !state.navigation.applying_preview()
        && !state.trial.busy();
    let waiting = page.is_some_and(|page| !page.ended && !can_continue(page));
    (continuing, waiting)
}

/// The run's actions. Continue is the one Primary while the run can go on; otherwise starting
/// or restarting is, unless the run waits on a reply or answer, when no action outranks those.
fn actions(state: &Writer) -> impl WidgetView<Writer> + use<> {
    let scale = state.ui_scale();
    let closing = state.phase() != Phase::Writing || state.session.read_only();
    let (continuing, _) = run_state(state);
    // A read-only project can still try its scenes with other inputs.
    let configure_disabled = state.phase() != Phase::Writing;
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

/// Starting, restarting or applying an edit first, and Cancel preparation while that is under
/// way: one pair in the head and, while the slip lies over the head, in the slip's heading row,
/// with the same names and states in both so each action keeps one name throughout. The slip sets
/// them on a tonal plate in short faces, so they read as actions beside its heading and its title
/// keeps its line at 200%, and when the pressed action becomes unavailable focus moves to Cancel,
/// then back once preparation ends, without leaving the slip.
pub(super) fn submission(
    state: &Writer,
    host: Host,
) -> impl xilem::view::FlexSequence<Writer> + use<> {
    let scale = state.ui_scale();
    let slip = host == Host::Slip;
    let closing = state.phase() != Phase::Writing || state.session.read_only();
    let unfinished = state.unfinished_trial_edit().is_some();
    let applying = state.navigation.applying_preview();
    let busy = state.trial.busy();
    let (continuing, waiting) = run_state(state);
    let retained = state.session.model().preview_page().is_some();
    let title = if applying {
        print::Title::named(
            if slip {
                "Applying…"
            } else {
                "Applying edit…"
            },
            "Applying edit…",
        )
    } else if unfinished {
        print::Title::named(
            if slip {
                "Apply edit"
            } else {
                "Apply edit and preview"
            },
            "Apply edit and preview",
        )
    } else {
        let name = state.trial.submission_caption(retained);
        let face = if slip || !state.trial.busy() {
            state.trial.submission_face(retained)
        } else {
            // The head has room for the whole caption while preparation is under way.
            name
        };
        print::Title::named(face, name)
    };
    (
        print::emphasised_returning(
            scale,
            title,
            &state.palette,
            // Quiet unless it is the run's next step, so Continue and the replies lead.
            (
                (!continuing && !waiting) || unfinished,
                if slip {
                    ControlStyle::Tonal
                } else {
                    ControlStyle::Action
                },
            ),
            (
                closing
                    || busy
                    || state.navigation.busy()
                    || state.work.busy()
                    || state.localisation.preview_blocked()
                    || state.reading.script().is_err()
                    || state.reading.script().is_ok_and(<[_]>::is_empty),
                slip,
            ),
            move |state: &mut Writer| {
                if unfinished {
                    state.apply_trial_edit()
                } else {
                    state.start_trial()
                }
            },
        ),
        (busy || applying).then(|| {
            let cancel = text_button(
                scale,
                if slip { "Cancel" } else { "Cancel preparation" },
                Writer::cancel_trial_preparation,
            )
            .accessible_label("Cancel preparation")
            .disabled(closing || (!applying && !state.trial.can_cancel()))
            .prop(ReturnFocus(slip));
            if slip {
                Either::A(styled(ControlStyle::Tonal, cancel))
            } else {
                Either::B(cancel)
            }
        }),
    )
}
