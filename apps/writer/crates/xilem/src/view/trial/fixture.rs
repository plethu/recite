//! Saving a finished run as a fixture, under the end of its transcript.
use super::*;
use crate::attention::{EntryContext, EntrySelects};
use crate::presentation::control_style::{ControlStyle, styled};
use crate::presentation::group::status;
use crate::presentation::marks::{GLYPH, wedge_glyph};
use crate::presentation::{Type, Typeset};
use recite_writer_app::trial::fixture::{Naming, Stage};
use recite_writer_session::fixtures::Saved;
use xilem::masonry::core::ArcStr;
use xilem::masonry::properties::{AccessibleDescription, AccessibleInvalid, AccessibleLabel};

const NAME_WIDTH: f64 = 240.;

pub(super) fn save(state: &Writer, measure: f64) -> Option<impl WidgetView<Writer> + use<>> {
    if !state.offers_run_fixture() {
        return None;
    }
    let content = match state.run_fixture() {
        None | Some(Stage::Proposing) => Either::A(offer(state)),
        Some(Stage::Naming(naming)) => Either::B(Either::A(form(state, naming, measure))),
        Some(Stage::Saved(saved)) => Either::B(Either::B(Either::A(done(state, saved, measure)))),
        Some(Stage::Refused(why)) => Either::B(Either::B(Either::B(
            flex_col((
                paragraph(state.ui_scale(), why.clone(), measure),
                offer(state),
            ))
            .cross_axis_alignment(CrossAxisAlignment::Start)
            .gap(space::SIBLINGS.px()),
        ))),
    };
    Some(
        flex_col((content,))
            .cross_axis_alignment(CrossAxisAlignment::Start)
            .prop(PaneEntry(state.unfinished_trial_edit().is_none()))
            .prop(EntryContext(true)),
    )
}

fn offer(state: &Writer) -> impl WidgetView<Writer> + use<> {
    text_button(
        state.ui_scale(),
        "Save run as fixture",
        Writer::propose_run_fixture,
    )
    .disabled(state.run_fixture_blocked())
}

fn form(state: &Writer, naming: &Naming, measure: f64) -> impl WidgetView<Writer> + use<> {
    let scale = state.ui_scale();
    let blocked = state.run_fixture_blocked();
    let folder = match naming.proposal.folder.as_str() {
        "" => "the project folder".to_owned(),
        folder => format!("{folder}/"),
    };
    let error = naming.refusal.clone().map(ArcStr::from);
    flex_col((
        label(scale, "Fixture name"),
        flex_row((
            sized_box(styled(
                if error.is_some() {
                    ControlStyle::InvalidField
                } else {
                    ControlStyle::Field
                },
                text_input(naming.name.clone(), Writer::name_run_fixture)
                    .on_enter(|state: &mut Writer, _| state.save_run_fixture())
                    .on_cancel(|state: &mut Writer, _| state.cancel_run_fixture())
                    .typeset(Type::Control, scale)
                    .disabled(blocked)
                    .prop(EntrySelects(true))
                    .prop(AccessibleLabel::new("Fixture name"))
                    .prop(AccessibleDescription {
                        description: error.clone(),
                    })
                    .prop(AccessibleInvalid::new(error.is_some())),
            ))
            .width((NAME_WIDTH * f64::from(scale)).min(measure).px()),
            text_button(scale, "Save fixture", Writer::save_run_fixture).disabled(blocked),
            print::action(scale, "Cancel", blocked, Writer::cancel_run_fixture),
        ))
        .cross_axis_alignment(CrossAxisAlignment::Center)
        .gap(space::SIBLINGS.px()),
        match error {
            Some(error) => Either::A(status(
                error.clone(),
                flex_row((
                    wedge_glyph(GLYPH * f64::from(scale), state.palette.error),
                    print::caption(scale, format!("Error: {error}"))
                        .color(state.palette.error)
                        .prop(LineBreaking::WordWrap)
                        .flex(1.),
                ))
                .cross_axis_alignment(CrossAxisAlignment::Center)
                .gap(space::UNIT.px())
                .width(measure.px()),
            )),
            None => Either::B(
                print::caption(
                    scale,
                    format!(
                        "Goes in {folder} and plays {} the same way again.",
                        naming.proposal.scene_name
                    ),
                )
                .color(state.palette.muted)
                .prop(LineBreaking::WordWrap)
                .width(measure.px()),
            ),
        },
    ))
    .cross_axis_alignment(CrossAxisAlignment::Start)
    .gap(space::SIBLINGS.px())
}

fn done(state: &Writer, saved: &Saved, measure: f64) -> impl WidgetView<Writer> + use<> {
    let scale = state.ui_scale();
    let key = saved.key.clone();
    let words = if saved.selected {
        format!("Saved as {key}.")
    } else {
        format!(
            "Saved as {key}. Coverage won't run it until fixtures under [discovery] in \
             recite.project.toml include it."
        )
    };
    flex_col((
        paragraph(scale, words, measure),
        text_button(scale, "Open fixture", move |state: &mut Writer| {
            state.open_coverage_fixture(&key);
        })
        .disabled(state.project_action_blocked() || state.external.busy()),
    ))
    .cross_axis_alignment(CrossAxisAlignment::Start)
    .gap(space::SIBLINGS.px())
}
