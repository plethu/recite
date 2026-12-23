//! Structural manuscript context never acquires source-mutating controls here.
use super::*;
use crate::presentation::space;
use xilem::core::one_of::Either;
use xilem::masonry::properties::LineBreaking;
pub(super) fn context(
    writer: &Writer,
    row: &beat::Context,
    width: f64,
) -> impl WidgetView<Writer> + use<> {
    let index = row.index;
    flex_col((
        (!row.groups.is_empty()).then(|| {
            paragraph(
                writer.ui_scale(),
                format!("Within {}", row.groups.join(" → ")),
                width,
            )
        }),
        // Continuations are one short line in interface type, whose fonts carry the arrow.
        if row.continuation {
            Either::A(
                label(
                    writer.ui_scale(),
                    row.pages.get(row.page.index()).cloned().unwrap_or_default(),
                )
                .prop(LineBreaking::WordWrap)
                .width(width.px()),
            )
        } else {
            Either::B(paragraph(
                writer.ui_scale(),
                row.pages.get(row.page.index()).cloned().unwrap_or_default(),
                width,
            ))
        },
        (row.pages.len() > 1).then(|| {
            flex_row((
                text_button(
                    writer.ui_scale(),
                    "Previous beat context part",
                    move |writer: &mut Writer| {
                        if let Some(row) = writer.localisation.context_row_mut(index) {
                            row.page = row.page.previous();
                        }
                    },
                )
                .disabled(row.page.is_first()),
                text_button(
                    writer.ui_scale(),
                    "More beat context",
                    move |writer: &mut Writer| {
                        if let Some(row) = writer.localisation.context_row_mut(index) {
                            row.page = row.page.next().within(row.pages.len());
                        }
                    },
                )
                .disabled(row.page.is_last_of(row.pages.len())),
            ))
            .gap(space::SIBLINGS.px())
        }),
    ))
    .cross_axis_alignment(CrossAxisAlignment::Start)
    .gap(space::SIBLINGS.px())
}
