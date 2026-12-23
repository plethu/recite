//! Source prose and navigation are one composed section of a translation entry.
use super::*;
use crate::presentation::print::section_heading;
use crate::presentation::space;
use crate::{localisation::source_navigation::SourceAction, presentation::manuscript_text};

pub(super) fn source(
    writer: &Writer,
    entry: &Entry,
    blocked: bool,
) -> impl WidgetView<Writer> + use<> {
    let scale = writer.ui_scale();
    let show_key = entry.key.clone();
    let preview_key = entry.key.clone();
    let blocked = blocked
        || writer.project_action_blocked()
        || writer.localisation.saving()
        || entry.source_location.is_none();
    flex_col((
        section_heading(scale, "Source passage"),
        entry.source_location.as_ref().map(|caption| {
            paragraph(
                scale,
                format!("Source location: {caption}"),
                entry_width(writer),
            )
        }),
        entry.source.get(entry.source_page.index()).map(|source| {
            flex_row((
                sized_box(manuscript_text(prose_size(writer), source.clone()))
                    .width(entry_width(writer).px()),
            ))
        }),
        (entry.source.len() > 1).then(|| {
            flex_row((
                text_button(
                    scale,
                    "Previous translation source part",
                    |writer: &mut Writer| {
                        if let Some(entry) = &mut writer.localisation.entry {
                            entry.source_page = entry.source_page.previous();
                        }
                    },
                )
                .disabled(entry.source_page.is_first()),
                text_button(scale, "More translation source", |writer: &mut Writer| {
                    if let Some(entry) = &mut writer.localisation.entry {
                        entry.source_page = entry.source_page.next();
                    }
                })
                .disabled(entry.source_page.is_last_of(entry.source.len())),
            ))
            .gap(space::SIBLINGS.px())
        }),
        entry
            .context
            .get(entry.context_page.index())
            .map(|context| {
                // The neighbouring lines are the script's words, so they are quoted under a label that
                // names who says them.
                let heading = context.speaker.as_deref().map_or_else(
                    || "Nearby source".to_owned(),
                    |id| format!("Nearby source · {}", writer.speaker_name(id)),
                );
                flex_col((
                    label(scale, heading).color(writer.palette.muted),
                    quoted(scale, context.text.clone(), entry_width(writer)),
                ))
                .cross_axis_alignment(CrossAxisAlignment::Start)
                .gap(space::UNIT.px())
            }),
        (entry.context.len() > 1).then(|| {
            flex_col((
                label(
                    scale,
                    format!(
                        "Source context part {} of {}",
                        entry.context_page.number(),
                        entry.context.len()
                    ),
                ),
                text_button(scale, "Previous source context", |writer: &mut Writer| {
                    if let Some(entry) = &mut writer.localisation.entry {
                        entry.context_page = entry.context_page.previous();
                    }
                })
                .disabled(entry.context_page.is_first()),
                text_button(scale, "More source context", |writer: &mut Writer| {
                    if let Some(entry) = &mut writer.localisation.entry {
                        entry.context_page = entry.context_page.next();
                    }
                })
                .disabled(entry.context_page.is_last_of(entry.context.len())),
            ))
            .cross_axis_alignment(CrossAxisAlignment::Start)
            .gap(space::SIBLINGS.px())
        }),
        text_button(scale, "Show source passage", move |writer: &mut Writer| {
            writer.open_translation_source(&show_key, SourceAction::Show)
        })
        .disabled(blocked),
        text_button(scale, "Preview this passage", move |writer: &mut Writer| {
            writer.open_translation_source(&preview_key, SourceAction::Preview)
        })
        .disabled(blocked),
    ))
    .cross_axis_alignment(CrossAxisAlignment::Start)
    .gap(space::TEXT.px())
}
