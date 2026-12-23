use super::*;
use crate::presentation::print::section_heading;
use crate::presentation::space;
use crate::presentation::tokens::size;
use crate::presentation::{Type, Typeset};
use recite_writer_session::localisation::{create, setup::languages};

pub(super) fn creation(writer: &Writer) -> Option<impl WidgetView<Writer> + use<>> {
    if !matches!(writer.localisation.destination, Destination::Create) {
        return None;
    }
    let scale = writer.ui_scale();
    let state = &writer.localisation.creation;
    let blocked = writer.project_action_blocked() || writer.localisation.slot.read_only();
    let path = writer
        .session
        .project_root()
        .zip(create::language(&state.selected).ok())
        .map(|(root, locale)| create::suggested_path(root, &locale.to_string()));
    Some(
        flex_col((
            section_heading(scale, "Add a language"),
            paragraph(
                scale,
                "Creates a new PO catalogue from this project's current \
                 sources. Apply manuscript fields first. Accepted unsaved \
                 source edits are included; source files stay unchanged.",
                size::MEASURE,
            ),
            label(scale, "Language name or tag"),
            text_input(state.query.clone(), |writer: &mut Writer, value| {
                writer.localisation.creation.query = value
            })
            .typeset(Type::Body, scale)
            .disabled(blocked)
            .prop(AccessibleLabel::new("Language name or tag")),
            text_button(
                scale,
                "Search languages",
                Writer::search_catalogue_languages,
            )
            .disabled(blocked),
            state.selected.is_empty().then(|| choices(writer)),
            (!state.query.trim().is_empty() && state.choices.is_empty()).then(|| {
                paragraph(
                    scale,
                    "Search by language name, native name or a tag such as fr-CA.",
                    size::MEASURE,
                )
            }),
            languages::caption(&state.selected).map(|caption| {
                paragraph(
                    scale,
                    format!("Selected language: {caption}"),
                    size::MEASURE,
                )
            }),
            (!state.selected.is_empty()).then(|| {
                text_button(scale, "Choose another language", |writer: &mut Writer| {
                    writer.localisation.creation.selected.clear()
                })
                .disabled(blocked)
            }),
            path.as_ref().map(|path| {
                let display = writer
                    .session
                    .project_root()
                    .and_then(|root| path.strip_prefix(root).ok())
                    .unwrap_or(path);
                paragraph(
                    scale,
                    format!("New catalogue: {}", display.display()),
                    size::MEASURE,
                )
            }),
            text_button(scale, "Create catalogue", Writer::create_catalogue)
                .disabled(blocked || path.is_none()),
            text_button(
                scale,
                "Return to translation queue",
                Writer::return_to_translation_queue,
            )
            .disabled(blocked),
        ))
        .cross_axis_alignment(CrossAxisAlignment::Start)
        .gap(space::TEXT.px()),
    )
}
fn choices(writer: &Writer) -> impl WidgetView<Writer> + use<> {
    let state = &writer.localisation.creation;
    let scale = writer.ui_scale();
    let choices = state
        .choices
        .iter()
        .skip(state.page.first_item(8))
        .take(8)
        .map(|choice| {
            let value = choice.value.clone();
            text_button(
                scale,
                format!("Choose {} · {}", choice.title, choice.value),
                move |writer: &mut Writer| writer.localisation.creation.selected.clone_from(&value),
            )
            .disabled(writer.project_action_blocked())
        })
        .collect::<Vec<_>>();
    flex_col((
        flex_col(choices)
            .cross_axis_alignment(CrossAxisAlignment::Start)
            .gap(space::SIBLINGS.px()),
        (state.choices.len() > 8).then(|| {
            flex_col((
                label(
                    scale,
                    format!(
                        "Languages {}–{} of {}",
                        state.page.first_item(8) + 1,
                        state.page.next().first_item(8).min(state.choices.len()),
                        state.choices.len()
                    ),
                ),
                text_button(scale, "Previous languages", |writer: &mut Writer| {
                    writer.localisation.creation.page = writer.localisation.creation.page.previous()
                })
                .disabled(state.page.is_first() || writer.project_action_blocked()),
                text_button(scale, "More languages", |writer: &mut Writer| {
                    writer.localisation.creation.page = writer.localisation.creation.page.next()
                })
                .disabled(
                    state.page.is_last_of(state.choices.len().div_ceil(8))
                        || writer.project_action_blocked(),
                ),
            ))
            .cross_axis_alignment(CrossAxisAlignment::Start)
            .gap(space::SIBLINGS.px())
        }),
    ))
    .cross_axis_alignment(CrossAxisAlignment::Start)
    .gap(space::SIBLINGS.px())
}
