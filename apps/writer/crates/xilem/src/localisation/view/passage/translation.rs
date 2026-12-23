//! Every field targets one catalogue lifetime, PO entry and plural arm.
use super::*;
use crate::presentation::space;
use crate::presentation::tokens::size;
use recite_core::po::PluralArm;
use recite_writer_session::localisation::catalogue::Draft;
mod review;

pub(super) fn translation(
    writer: &Writer,
    row: &beat::PassageRow,
    width: f64,
) -> impl WidgetView<Writer> + use<> {
    let current = row
        .translation
        .as_ref()
        .filter(|translation| {
            writer.localisation.slot.identity() == Some(&translation.key.catalogue)
        })
        .and_then(|translation| {
            writer
                .localisation
                .slot
                .draft(translation.key.id)
                .map(|draft| (translation, draft))
        });
    flex_col((
        current
            .as_ref()
            .map(|(translation, draft)| fields(writer, row, translation, draft, width)),
        current.is_none().then(|| {
            print::meta(
                writer.ui_scale(),
                if writer.localisation.has_catalogue() {
                    "No catalogue entry yet"
                } else {
                    "No catalogue selected"
                },
            )
            .color(writer.palette.muted)
        }),
    ))
    .cross_axis_alignment(CrossAxisAlignment::Start)
    .gap(space::SIBLINGS.px())
}
fn fields(
    writer: &Writer,
    row: &beat::PassageRow,
    translation: &beat::Translation,
    draft: &Draft,
    width: f64,
) -> impl WidgetView<Writer> + use<> {
    let key = &translation.key;
    let blocked = writer.localisation.slot.read_only() || writer.phase() != Phase::Writing;
    // The language heads the field as the speaker heads the source; the margin toggle carries
    // the review state, so only what it cannot say joins the caption.
    let note = match writer.localisation.slot.owner() {
        None => Some("Catalogue action in progress".to_owned()),
        Some(owner) => match TranslationStatus::for_entry(&owner.catalogue, key.id) {
            status @ TranslationStatus::SourceChanged => Some(status.label()),
            _ => None,
        },
    };
    let caption = [writer.localisation.language_name(), note]
        .into_iter()
        .flatten()
        .collect::<Vec<_>>()
        .join(" · ");
    let forms = draft
        .forms
        .iter()
        .enumerate()
        .skip(row.form_page.first_item(4))
        .take(4)
        .map(|(arm, value)| {
            let update = key.clone();
            let height = field_height(value, prose_size(writer), width);
            let input = text_input(value.clone(), move |writer: &mut Writer, value| {
                writer.update_translation(&update, PluralArm::new(arm), value)
            })
            .insert_newline(InsertNewline::OnEnter)
            .font("Literata")
            .text_size(prose_size(writer))
            .disabled(blocked)
            .prop(TranslationField::new(key.clone()))
            .prop(AccessibleLabel::new(passage_field_name(
                row.number.ordinal(),
                translation.details.plural.spoken_form(arm),
            )));
            (
                arm,
                flex_col((
                    (draft.forms.len() > 1).then(|| {
                        paragraph(
                            writer.ui_scale(),
                            translation.details.plural.form_caption(arm),
                            width,
                        )
                    }),
                    sized_box(keyed((key.clone(), arm), input)).dims((width.px(), height.px())),
                ))
                .gap(space::SIBLINGS.px()),
            )
        })
        .collect();
    let save = key.clone();
    let discard = key.clone();
    let changed = writer
        .localisation
        .slot
        .owner()
        .is_some_and(|owner| owner.catalogue.changed(key.id));
    flex_col((
        (!caption.is_empty()).then(|| {
            print::caps(writer.ui_scale(), caption)
                .color(writer.palette.muted)
                .prop(LineBreaking::WordWrap)
                .width(width.px())
        }),
        column(forms),
        form_pages(writer, row, draft, blocked),
        review::margin(writer, row, (translation, draft), blocked, width),
        review::details(writer, row, translation, blocked, width),
        changed.then(|| {
            flex_row((
                text_button(
                    writer.ui_scale(),
                    "Save translation",
                    move |writer: &mut Writer| writer.save_translation_key(&save),
                )
                .disabled(
                    blocked || writer.project_jobs_busy() || !translation.details.plural.valid(),
                ),
                text_button(
                    writer.ui_scale(),
                    "Discard draft",
                    move |writer: &mut Writer| writer.discard_translation(&discard),
                )
                .disabled(blocked || writer.localisation.saving()),
            ))
            .direction(if width < 300. * f64::from(writer.ui_scale()) {
                Axis::Vertical
            } else {
                Axis::Horizontal
            })
            .cross_axis_alignment(CrossAxisAlignment::Start)
            .gap(space::SIBLINGS.px())
        }),
    ))
    .cross_axis_alignment(CrossAxisAlignment::Start)
    .gap(space::SIBLINGS.px())
}
fn form_pages(
    writer: &Writer,
    row: &beat::PassageRow,
    draft: &Draft,
    blocked: bool,
) -> Option<impl WidgetView<Writer> + use<>> {
    (draft.forms.len() > 4).then(|| {
        let previous = row.source.id.clone();
        let next = previous.clone();
        let form_pages = draft.forms.len().div_ceil(4);
        flex_row((
            text_button(
                writer.ui_scale(),
                "Previous plural forms",
                move |writer: &mut Writer| {
                    if let Some(row) = writer.translation_row_mut(&previous) {
                        row.form_page = row.form_page.previous();
                    }
                },
            )
            .disabled(blocked || row.form_page.is_first()),
            text_button(
                writer.ui_scale(),
                "More plural forms",
                move |writer: &mut Writer| {
                    if let Some(row) = writer.translation_row_mut(&next) {
                        row.form_page = row.form_page.next().within(form_pages);
                    }
                },
            )
            .disabled(blocked || row.form_page.is_last_of(form_pages)),
        ))
        .gap(space::SIBLINGS.px())
    })
}

fn field_height(value: &str, font: f32, width: f64) -> f64 {
    let line = f64::from(font) * 1.4;
    let columns = size::fitting(width, f64::from(font) * 0.55).max(1);
    let lines = value
        .lines()
        .count()
        .max(value.chars().count().div_ceil(columns));
    (size::count(lines) * line + 24.).clamp(line + 24., (line + 24.).max(300.))
}

/// "Translation · passage 3", followed by the plural form as spoken, such as " · One: 0, 1".
fn passage_field_name(passage: impl std::fmt::Display, form: Option<String>) -> String {
    match form {
        Some(form) => format!("Translation · passage {passage} · {form}"),
        None => format!("Translation · passage {passage}"),
    }
}
