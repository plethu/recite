use super::*;
use crate::WriterLayout;
use crate::presentation::source_text;
use crate::presentation::space;
use recite_writer_session::PageIndex;
use recite_writer_session::preview::trace::RecordIndex;

pub(super) fn record(
    writer: &Writer,
    projection: RecordPage,
    disabled: bool,
) -> impl WidgetView<Writer> + use<> {
    let RecordPage {
        index,
        summary,
        page,
        pages,
        fields,
    } = projection;
    let scale = writer.ui_scale();
    let fields = fields
        .into_iter()
        .map(|preview| field(writer, preview, index, disabled))
        .collect::<Vec<_>>();
    flex_col((
        text_button(
            scale,
            "Return to trace records",
            move |writer: &mut Writer| {
                writer.trial.trace.place = Place::List { page: index.page() }
            },
        )
        .disabled(disabled),
        paragraph(
            scale,
            format!("Trace record {} · {summary}", index.number()),
            writer.script_width(),
        ),
        flex_col(fields)
            .cross_axis_alignment(CrossAxisAlignment::Start)
            .gap(space::TEXT.px()),
        (pages > 1).then(|| {
            flex_col((
                label(
                    scale,
                    format!("Record details · page {} of {pages}", page.number()),
                ),
                text_button(
                    scale,
                    "Previous record details",
                    move |writer: &mut Writer| {
                        writer.trial.trace.place = Place::Record {
                            index,
                            page: page.previous(),
                        }
                    },
                )
                .disabled(disabled || page.is_first()),
                text_button(scale, "More record details", move |writer: &mut Writer| {
                    writer.trial.trace.place = Place::Record {
                        index,
                        page: page.next(),
                    }
                })
                .disabled(disabled || page.is_last_of(pages)),
            ))
            .cross_axis_alignment(CrossAxisAlignment::Start)
            .gap(space::SIBLINGS.px())
        }),
    ))
    .cross_axis_alignment(CrossAxisAlignment::Start)
    .gap(space::TEXT.px())
}
fn field(
    writer: &Writer,
    preview: FieldPreview,
    record: RecordIndex,
    disabled: bool,
) -> impl WidgetView<Writer> + use<> {
    let scale = writer.ui_scale();
    let caption = format!("Read complete trace value · {}", preview.name);
    let field = preview.index;
    let value = if preview.truncated {
        format!("{}…", preview.value)
    } else {
        preview.value
    };
    flex_col((
        paragraph(scale, preview.name, writer.script_width()),
        flex_row((sized_box(source_text(14. * scale, value)).width(writer.script_width().px()),)),
        preview.truncated.then(|| {
            flex_row((sized_box(
                button(
                    label(scale, caption).prop(LineBreaking::WordWrap),
                    move |writer: &mut Writer| {
                        writer.trial.trace.place = Place::Value(ValuePosition {
                            record,
                            field,
                            part: PageIndex::FIRST,
                        })
                    },
                )
                .disabled(disabled),
            )
            .width(writer.script_width().px()),))
        }),
    ))
    .cross_axis_alignment(CrossAxisAlignment::Start)
    .gap(space::SIBLINGS.px())
}
