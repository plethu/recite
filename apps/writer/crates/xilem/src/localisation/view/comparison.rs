use super::*;
use crate::presentation::print::section_heading;
use crate::presentation::space;
use crate::presentation::tokens::size;

pub(super) fn comparison(writer: &Writer) -> Option<impl WidgetView<Writer> + use<>> {
    let state = &writer.localisation;
    let comparison = state.comparison.as_ref()?;
    let scale = writer.ui_scale();
    let current = state.slot.owner().is_some_and(|owner| {
        owner
            .catalogue
            .comparison_is_current(&comparison.inspection)
    });
    let blocked = writer.project_action_blocked() || state.slot.read_only();
    Some(
        flex_col((
            section_heading(scale, "Catalogue disk comparison"),
            text_button(
                scale,
                "Return to translation queue",
                |writer: &mut Writer| writer.catalogue_action(work::Action::Query),
            )
            .disabled(blocked),
            comparison.changes.get(comparison.page.index()).map(|row| {
                flex_col((
                    paragraph(
                        scale,
                        format!(
                            "{} · part {} of {}",
                            row.caption,
                            comparison.page.number(),
                            comparison.changes.len()
                        ),
                        size::MEASURE,
                    ),
                    versions::versions(
                        writer,
                        row,
                        "Writer translation draft",
                        "Inspected PO translation",
                    ),
                ))
                .cross_axis_alignment(CrossAxisAlignment::Start)
                .gap(space::SIBLINGS.px())
            }),
            comparison.changes.is_empty().then(|| {
                paragraph(
                    scale,
                    "There are no translation drafts to compare with the \
                     inspected PO file.",
                    size::MEASURE,
                )
            }),
            (comparison.changes.len() > 1).then(|| {
                flex_col((
                    text_button(
                        scale,
                        "Previous catalogue comparison",
                        |writer: &mut Writer| {
                            if let Some(comparison) = &mut writer.localisation.comparison {
                                comparison.page = comparison.page.previous();
                            }
                        },
                    )
                    .disabled(comparison.page.is_first()),
                    text_button(scale, "More catalogue comparison", |writer: &mut Writer| {
                        if let Some(comparison) = &mut writer.localisation.comparison {
                            comparison.page = comparison.page.next();
                        }
                    })
                    .disabled(comparison.page.is_last_of(comparison.changes.len())),
                ))
                .cross_axis_alignment(CrossAxisAlignment::Start)
                .gap(space::SIBLINGS.px())
            }),
            (!current).then(|| {
                paragraph(
                    scale,
                    "The catalogue changed since this comparison. Inspect it \
                     again before choosing a version.",
                    size::MEASURE,
                )
            }),
            text_button(
                scale,
                "Inspect current catalogue disk version",
                Writer::compare_catalogue,
            )
            .disabled(blocked),
            text_button(scale, "Keep translation drafts", |writer: &mut Writer| {
                writer.resolve_catalogue(ExternalDecision::KeepDrafts)
            })
            .disabled(blocked || !current),
            paragraph(
                scale,
                "Keeps compatible drafts against the inspected PO file and \
                 marks them for review. Save publishes them.",
                size::MEASURE,
            ),
            text_button(scale, "Use inspected PO file", |writer: &mut Writer| {
                writer.resolve_catalogue(ExternalDecision::UseDisk)
            })
            .disabled(blocked || !current),
            paragraph(
                scale,
                "Discards current translation drafts and loads the inspected PO file.",
                size::MEASURE,
            ),
        ))
        .cross_axis_alignment(CrossAxisAlignment::Start)
        .gap(space::TEXT.px()),
    )
}
