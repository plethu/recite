//! Bounded native components inspect the same trace as the running conversation.
use super::*;
use crate::WriterLayout;
use crate::presentation::space;
use recite_runtime::preview::PreviewTrace;
use recite_writer_session::PageIndex;
use recite_writer_session::preview::trace::{
    FieldPreview, ListPage, Place, Projection, RecordPage, Section, ValuePage, ValuePosition,
};
use xilem::{masonry::properties::LineBreaking, views::button};
mod record;
mod value;

/// The head's toggle for the running preview's trace, once it has one.
pub(super) fn toggle(writer: &Writer, disabled: bool) -> Option<impl WidgetView<Writer> + use<>> {
    writer.session.model().preview_trace()?;
    Some(print::action_disclosing(
        writer.ui_scale(),
        // The sheet's own head says preview; the name keeps it for assistive technology.
        ("Trace", "Preview trace"),
        (writer.trial.trace.open, disabled),
        |writer: &mut Writer| writer.trial.trace.open.toggle(),
    ))
}

/// The trace under the transcript, while open.
pub(super) fn panel(writer: &Writer, disabled: bool) -> Option<impl WidgetView<Writer> + use<>> {
    let trace = writer.session.model().preview_trace()?;
    writer
        .trial
        .trace
        .open
        .then(|| contents(writer, trace, disabled))
}
fn contents(
    writer: &Writer,
    trace: &PreviewTrace,
    disabled: bool,
) -> impl WidgetView<Writer> + use<> {
    let body = match writer.trial.trace.project(trace) {
        Projection::List(page) => list(writer, page, disabled).boxed(),
        Projection::Record(page) => record::record(writer, page, disabled).boxed(),
        Projection::Value(page) => value::value(writer, page, disabled).boxed(),
    };
    flex_col((
        print::section_heading(writer.ui_scale(), "Runtime trace"),
        paragraph(writer.ui_scale(), "These records belong to the running preview. Events retain capture order; translation and plural lookups have their own ordered lists.", writer.script_width()),
        sections(writer, disabled),
        body,
    )).cross_axis_alignment(CrossAxisAlignment::Start).gap(space::TEXT.px())
}
fn sections(writer: &Writer, disabled: bool) -> impl WidgetView<Writer> + use<> {
    let section = writer.trial.trace.section;
    let choices = [Section::Events, Section::Localisation, Section::Plurals]
        .into_iter()
        .map(|next| {
            let caption = format!(
                "Trace: {}{}",
                next.caption(),
                if next == section { " · current" } else { "" }
            );
            text_button(writer.ui_scale(), caption, move |writer: &mut Writer| {
                writer.trial.trace.select(next)
            })
            .disabled(disabled || next == section)
        })
        .collect::<Vec<_>>();
    flex_col(choices)
        .cross_axis_alignment(CrossAxisAlignment::Start)
        .gap(space::SIBLINGS.px())
}
fn list(writer: &Writer, projection: ListPage, disabled: bool) -> impl WidgetView<Writer> + use<> {
    let ListPage {
        section,
        total,
        page,
        pages,
        rows,
    } = projection;
    let scale = writer.ui_scale();
    let rows = rows
        .into_iter()
        .map(|row| {
            let index = row.index;
            flex_row((sized_box(
                button(
                    label(
                        scale,
                        format!("Open trace record {} · {}", index.number(), row.summary),
                    )
                    .prop(LineBreaking::WordWrap),
                    move |writer: &mut Writer| {
                        writer.trial.trace.place = Place::Record {
                            index,
                            page: PageIndex::FIRST,
                        }
                    },
                )
                .disabled(disabled),
            )
            .width(writer.script_width().px()),))
        })
        .collect::<Vec<_>>();
    flex_col((
        label(
            scale,
            format!(
                "{} · {total} records · page {} of {pages}",
                section.caption(),
                page.number()
            ),
        ),
        (total == 0).then(|| label(scale, "No records in this preview.")),
        flex_col(rows)
            .cross_axis_alignment(CrossAxisAlignment::Start)
            .gap(space::SIBLINGS.px()),
        (pages > 1).then(|| {
            flex_col((
                text_button(
                    scale,
                    "Previous trace records",
                    move |writer: &mut Writer| {
                        writer.trial.trace.place = Place::List {
                            page: page.previous(),
                        }
                    },
                )
                .disabled(disabled || page.is_first()),
                text_button(scale, "More trace records", move |writer: &mut Writer| {
                    writer.trial.trace.place = Place::List { page: page.next() }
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

#[cfg(test)]
mod tests;
