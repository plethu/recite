//! Bounded declaration action feedback is shared by source and producer screens.
use super::*;
use crate::presentation::print::section_heading;
use crate::presentation::tokens::size;
pub fn panel(writer: &Writer) -> Option<impl WidgetView<Writer> + use<>> {
    let page = writer
        .workspaces
        .schema_feedback
        .get(writer.workspaces.schema_feedback_page.index())?;
    let scale = writer.ui_scale();
    Some(
        flex_col((
            section_heading(scale, "Declaration action result"),
            paragraph(scale, page.clone(), size::MEASURE),
            flex_row((
                text_button(scale, "Previous schema result", |writer: &mut Writer| {
                    writer.workspaces.schema_feedback_page =
                        writer.workspaces.schema_feedback_page.previous()
                })
                .disabled(writer.workspaces.schema_feedback_page.is_first()),
                text_button(scale, "More schema result", |writer: &mut Writer| {
                    writer.workspaces.schema_feedback_page =
                        writer.workspaces.schema_feedback_page.next()
                })
                .disabled(
                    writer.workspaces.schema_feedback_page.number()
                        >= writer.workspaces.schema_feedback.len(),
                ),
            )),
        ))
        .cross_axis_alignment(CrossAxisAlignment::Start),
    )
}
