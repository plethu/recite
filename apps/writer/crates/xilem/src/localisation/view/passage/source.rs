use super::*;
use crate::presentation::space;
use crate::presentation::{
    control_style::{ControlStyle, styled},
    manuscript_text,
};
use crate::presentation::{disclosure_width, route_name, route_toggle};
use crate::view::reference;
use recite_writer_app::reading::ReplyNumber;
use recite_writer_model::PassageKind;
use xilem::accessibility::Accessibility;

pub(super) fn source(
    writer: &Writer,
    row: &beat::PassageRow,
    width: f64,
) -> impl WidgetView<Writer> + use<> {
    let caption = match &row.source.kind {
        PassageKind::Dialogue { speaker } => speaker.as_deref().map_or_else(
            || "Narration".into(),
            |id| writer.speaker_name(id).to_owned(),
        ),
        PassageKind::Choice { .. } => format!("Reply {}", row.reply.unwrap_or(ReplyNumber::FIRST)),
    };
    let anchor = row.source.id.clone();
    let previous = anchor.clone();
    let next = anchor;
    flex_col((
        print::caps(writer.ui_scale(), caption)
            .color(writer.palette.accent)
            .prop(LineBreaking::WordWrap)
            .width(width.px()),
        manuscript_text(
            prose_size(writer),
            row.pages
                .get(row.source_page.index())
                .cloned()
                .unwrap_or_default(),
        )
        .width(width.px()),
        destination(writer, row, width),
        (row.pages.len() > 1).then(|| {
            flex_col((
                label(
                    writer.ui_scale(),
                    format!(
                        "Source part {} of {}",
                        row.source_page.number(),
                        row.pages.len()
                    ),
                ),
                flex_row((
                    text_button(
                        writer.ui_scale(),
                        "Previous source part",
                        move |writer: &mut Writer| {
                            if let Some(row) = writer.translation_row_mut(&previous) {
                                row.source_page = row.source_page.previous();
                            }
                        },
                    )
                    .disabled(row.source_page.is_first())
                    .accessible_label(format!("Previous source part · {}", row.source.id)),
                    text_button(
                        writer.ui_scale(),
                        "More source passage",
                        move |writer: &mut Writer| {
                            if let Some(row) = writer.translation_row_mut(&next) {
                                row.source_page = row.source_page.next().within(row.pages.len());
                            }
                        },
                    )
                    .disabled(row.source_page.is_last_of(row.pages.len()))
                    .accessible_label(format!("More source passage · {}", row.source.id)),
                ))
                .gap(space::SIBLINGS.px()),
            ))
            .gap(space::SIBLINGS.px())
        }),
    ))
    .cross_axis_alignment(CrossAxisAlignment::Start)
    .gap(space::SIBLINGS.px())
}

fn destination(
    writer: &Writer,
    row: &beat::PassageRow,
    width: f64,
) -> Option<impl WidgetView<Writer> + use<>> {
    let PassageKind::Choice {
        destination: Some(destination),
    } = &row.source.kind
    else {
        return None;
    };
    let target = destination.clone();
    let terminal = destination == "END";
    Some(
        flex_col((
            terminal.then(|| print::end_mark(writer.ui_scale(), &writer.palette)),
            (!terminal).then(|| {
                styled(
                    ControlStyle::Action,
                    button(
                        route_toggle(
                            (writer.ui_scale(), writer.ui_scale()),
                            writer.destination_expanded(destination),
                            writer.palette.teal_text,
                            14. * writer.ui_scale(),
                            label(writer.ui_scale(), destination.clone())
                                .color(writer.palette.teal_text)
                                .prop(LineBreaking::WordWrap)
                                .width(
                                    (width - 24. - disclosure_width(writer.ui_scale()))
                                        .max(80.)
                                        .px(),
                                ),
                        ),
                        move |writer: &mut Writer| {
                            writer.toggle_destination_preview(target.clone())
                        },
                    )
                    .expanded(writer.destination_expanded(destination))
                    .disabled(writer.project_action_blocked())
                    .background_color(writer.palette.surface)
                    .accessible_label(route_name(destination)),
                )
            }),
            (!terminal).then(|| reference::destination(writer, destination, width)),
        ))
        .cross_axis_alignment(CrossAxisAlignment::Start)
        .gap(space::SIBLINGS.px()),
    )
}
