use super::*;
use crate::WriterLayout;
use crate::presentation::source_text;
use crate::presentation::space;

pub(super) fn value(
    writer: &Writer,
    projection: ValuePage,
    disabled: bool,
) -> impl WidgetView<Writer> + use<> {
    let ValuePage {
        position,
        summary,
        value,
    } = projection;
    let scale = writer.ui_scale();
    flex_col((
        text_button(
            scale,
            "Return to trace record",
            move |writer: &mut Writer| {
                writer.trial.trace.place = Place::Record {
                    index: position.record,
                    page: position.field.page(),
                }
            },
        )
        .disabled(disabled),
        paragraph(
            scale,
            format!("Trace record {} · {summary}", position.record.number()),
            writer.script_width(),
        ),
        paragraph(scale, value.name.into_owned(), writer.script_width()),
        label(
            scale,
            format!("Value part {} of {}", value.part.number(), value.parts),
        ),
        flex_row((
            sized_box(source_text(14. * scale, value.value)).width(writer.script_width().px()),
        )),
        (value.parts > 1).then(|| {
            flex_col((
                text_button(
                    scale,
                    "Previous trace value part",
                    move |writer: &mut Writer| {
                        writer.trial.trace.place = Place::Value(ValuePosition {
                            part: position.part.previous(),
                            ..position
                        })
                    },
                )
                .disabled(disabled || position.part.is_first()),
                text_button(scale, "More trace value", move |writer: &mut Writer| {
                    writer.trial.trace.place = Place::Value(ValuePosition {
                        part: position.part.next(),
                        ..position
                    })
                })
                .disabled(disabled || position.part.is_last_of(value.parts)),
            ))
            .cross_axis_alignment(CrossAxisAlignment::Start)
            .gap(space::SIBLINGS.px())
        }),
    ))
    .cross_axis_alignment(CrossAxisAlignment::Start)
    .gap(space::TEXT.px())
}
