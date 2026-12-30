//! A bounded action panel leaves the writing workspace allocated and retained.
use super::*;
use crate::app::keyboard::ReturnFocus;
use crate::app::picker::Search;
use crate::attention::{Pane, Region};
use crate::presentation::pane;
use crate::presentation::slip::slip;
use crate::presentation::space;
use crate::presentation::{Type, Typeset};
use crate::presentation::{group::named, print};
use recite_core::STABLE_ID_FIELD_PREFIX;
use xilem::view::portal;
use xilem::{
    core::{MessageResult, map_message_result},
    masonry::kurbo::Axis,
};

pub(in crate::view) fn panel(state: &Writer) -> impl WidgetView<Writer> + use<> {
    let scale = state.ui_scale();
    let width = (600. * f64::from(scale))
        .min(state.viewport.width - 48.)
        .max(280.);
    slip(
        &state.palette,
        sized_box(named(
            "Document actions menu",
            flex_col((
                flex_row((
                    label(scale, "Document actions")
                        .typeset(Type::Section, scale)
                        .flex(1.),
                    print::action(
                        scale,
                        "Dismiss document actions",
                        false,
                        Writer::dismiss_document_menu,
                    ),
                ))
                .gap(space::SIBLINGS.px()),
                map_message_result(
                    flex_col((
                        pane(
                            "Workspace actions",
                            portal(content(state, width - 26.)).constrain_horizontal(true),
                        )
                        .flex(1.),
                        footer(state),
                    ))
                    .cross_axis_alignment(CrossAxisAlignment::Stretch)
                    .gap(space::TEXT.px()),
                    |state: &mut Writer, result: MessageResult<()>| {
                        if matches!(result, MessageResult::Action(())) {
                            state.finish_document_menu_action();
                        }
                        result
                    },
                )
                .flex(1.),
            ))
            .cross_axis_alignment(CrossAxisAlignment::Stretch)
            .gap(space::TEXT.px())
            .prop(Region(Some(Pane::DocumentActions))),
        ))
        .dims((width.px(), (state.viewport.height * 0.65).px()))
        .padding(space::KINDS.px()),
    )
}

fn action_axis(state: &Writer, width: f64) -> Axis {
    if width < 560. * f64::from(state.ui_scale()) {
        Axis::Vertical
    } else {
        Axis::Horizontal
    }
}

fn content(state: &Writer, width: f64) -> impl WidgetView<Writer> + use<> {
    let scale = state.ui_scale();
    let closing = state.phase() != Phase::Writing;
    let axis = action_axis(state, width);
    flex_col((
        workspace_entries(state, axis),
        state.reading.selected.as_ref().map(|_| {
            text_button(scale, "Read beat", Writer::read_current)
                .disabled(closing || state.navigation.busy() || state.work.busy())
        }),
        state.reading.selected_passage().map(|passage| {
            flex_col((
                label(
                    scale,
                    format!("Passage · {STABLE_ID_FIELD_PREFIX}{}", passage.id),
                ),
                manuscript::draft_actions(state, true, axis),
                matches!(
                    passage.kind,
                    recite_writer_model::PassageKind::Choice { .. }
                )
                .then(|| reading::reply_actions(state, &passage.id)),
            ))
            .cross_axis_alignment(CrossAxisAlignment::Start)
            .gap(space::SIBLINGS.px())
        }),
        flex_row((
            text_button(scale, "Redo applied", |state: &mut Writer| {
                state.undo_redo(true)
            })
            .disabled(closing || state.navigation.busy() || state.work.busy()),
            text_button(scale, "Undo applied", |state: &mut Writer| {
                state.undo_redo(false)
            })
            .disabled(closing || state.navigation.busy() || state.work.busy()),
            text_button(scale, "Configure preview", Writer::configure_trial).disabled(closing),
        ))
        .direction(axis)
        .cross_axis_alignment(CrossAxisAlignment::Start)
        .gap(space::SIBLINGS.px()),
        flex_row((
            state.session.project().is_some().then(|| {
                text_button(scale, "Open in editor", Writer::open_editor).disabled(
                    closing
                        || state.work.busy()
                        || state.navigation.busy()
                        || state.external.busy(),
                )
            }),
            (state.session.project().is_some() && state.editor.is_some()).then(|| {
                text_button(scale, "Use system default", Writer::open_system_editor).disabled(
                    closing
                        || state.work.busy()
                        || state.navigation.busy()
                        || state.external.busy(),
                )
            }),
        ))
        .direction(axis)
        .cross_axis_alignment(CrossAxisAlignment::Start)
        .gap(space::SIBLINGS.px()),
        flex_row((
            state
                .work
                .preparing_editor()
                .then(|| text_button(scale, "Cancel editor launch", Writer::cancel_editor_launch)),
            state.session.project().is_some().then(|| {
                text_button(scale, "Reload (keep recovery copy)", Writer::reload)
                    .disabled(closing || state.work.busy() || state.navigation.busy())
            }),
            state.session.project().is_some().then(|| {
                text_button(scale, "Compare disk changes", Writer::compare_disk_changes)
                    .disabled(state.project_action_blocked())
            }),
        ))
        .direction(axis)
        .cross_axis_alignment(CrossAxisAlignment::Start)
        .gap(space::SIBLINGS.px()),
    ))
    .cross_axis_alignment(CrossAxisAlignment::Start)
    .gap(space::TEXT.px())
}

/// The app's workspace actions, folded into the same menu as the document's.
fn workspace_entries(state: &Writer, axis: Axis) -> impl WidgetView<Writer> + use<> {
    let scale = state.ui_scale();
    let blocked = state.phase() != Phase::Writing;
    flex_row((
        text_button(scale, "Projects", Writer::request_projects).disabled(blocked),
        text_button(scale, "Settings", Writer::request_settings).disabled(blocked),
        text_button(scale, "Go to", |state: &mut Writer| {
            state.request_search(Search::GoTo)
        })
        .disabled(blocked),
        state.session.project().map(|_| {
            text_button(scale, "Find project text", |state: &mut Writer| {
                state.request_search(Search::ProjectText)
            })
            .disabled(blocked)
        }),
        state.session.project().is_some().then(|| {
            print::action(
                scale,
                "Export project…",
                state.project_action_blocked(),
                Writer::request_export_project,
            )
            .prop(ReturnFocus(true))
        }),
    ))
    .direction(axis)
    .cross_axis_alignment(CrossAxisAlignment::Start)
    .gap(space::SIBLINGS.px())
}

fn footer(state: &Writer) -> impl WidgetView<Writer> + use<> {
    let scale = state.ui_scale();
    let closing = state.phase() != Phase::Writing;
    flex_row((
        state.session.project().is_some().then(|| {
            text_button(scale, "Save file", Writer::save).disabled(
                closing
                    || state.work.busy()
                    || state.localisation.saving()
                    || state.navigation.busy()
                    || state.source_repair_pending(),
            )
        }),
        state.session.project().is_some().then(|| {
            text_button(scale, "Save all", Writer::save_all).disabled(
                closing
                    || state.work.busy()
                    || state.localisation.saving()
                    || state.localisation.working()
                    || state.navigation.busy()
                    || state.source_repair_pending(),
            )
        }),
        text_button(scale, "Focus writing", Writer::toggle_focus)
            .disabled(closing || state.work.busy() || state.navigation.busy()),
        text_button(scale, "Close", Writer::request_close).disabled(closing),
    ))
    .cross_axis_alignment(CrossAxisAlignment::Start)
    .gap(space::SIBLINGS.px())
}
