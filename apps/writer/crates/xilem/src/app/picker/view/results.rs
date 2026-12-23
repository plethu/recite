//! One 32px line per result: the title on the left, its shortcut or description as Meta on the
//! right, and the active result marked by the row's `selected` state. A row that quotes the
//! script, a passage or a project match, sets the words in the Quote role in ink, half the row,
//! since they are what the writer recognises.
use super::*;
use crate::presentation::Type;
use crate::presentation::marks::underscored;
use crate::presentation::row::{listed, row};
use crate::presentation::sheet_text::one_line;
use recite_writer_app::presentation::emphasis::{from_marks, from_match};
use xilem::accessibility::Accessibility;
use xilem::masonry::properties::Dimensions;
use xilem::masonry::widgets::{FlexBasis, FlexParams};
use xilem::peniko::Color;

/// The title's share of a result line against its description's one.
const TITLE_SHARE: f64 = 2.;
/// A quoting row splits evenly, so a find result keeps its file, beat and speaker beside the words.
const QUOTING_TITLE_SHARE: f64 = 1.;
/// The most characters a quote shows ahead of its match: its half of the row holds about forty,
/// and fewer at 200%. The row's name still reads the excerpt from its start.
const QUOTE_LEAD: usize = 12;

pub(super) fn result(
    app: &App,
    entry: &Entry,
    position: usize,
    active_index: usize,
    width: f64,
) -> impl WidgetView<App> + use<> {
    let scale = crate::presentation::scale(&app.preferences.config.writer);
    let palette = &app.theme.palette;
    let query = app
        .picker
        .as_ref()
        .map_or_else(String::new, |picker| picker.query.clone());
    let selected = position == active_index;
    let enabled = match entry.item {
        Item::Command(command) => app.command_enabled(command),
        Item::Location(_) | Item::Lookup(_) | Item::Passage { .. } => app
            .writer
            .as_ref()
            .is_some_and(|writer| !writer.navigation.busy() && !writer.work.busy()),
        Item::Rule(_) | Item::Destination(_) | Item::Speaker(_) | Item::RenameBeat(_) => app
            .picker
            .as_ref()
            .zip(app.writer.as_ref())
            .is_some_and(|(picker, writer)| match &picker.purpose {
                Purpose::Editor(request) => request.is_current(writer),
                Purpose::Search(_) => false,
            }),
    };
    let detail = if !enabled {
        "Unavailable in this context".into()
    } else if app.picker.as_ref().is_some_and(Picker::one_kind) {
        // Every result is of one kind, which the slip's title already says.
        String::new()
    } else {
        match &entry.item {
            Item::Passage { .. } => app
                .picker
                .as_ref()
                .and_then(|picker| picker.previews.get(position))
                .unwrap_or_default()
                .to_owned(),
            _ => entry.detail.clone(),
        }
    };
    let quotes = enabled
        && (matches!(entry.item, Item::Passage { .. })
            || app
                .picker
                .as_ref()
                .is_some_and(|picker| picker.mode() == Mode::ProjectText));
    let name = entry.spoken(quotes.then_some(detail.as_str()));
    // The row's padding and border either side, so the line fills the row; one Control line
    // tall, so every result is one 32px row.
    let line = width - 2. * crate::presentation::control_inset(scale);
    let height = f64::from(Type::Control.metrics().1 * scale);
    let speaker = !quotes && matches!(entry.item, Item::Speaker(_));
    // A speaker's id keeps its own width, shortened only past half the row, and the name takes
    // the rest.
    let (title_share, detail_share) = if speaker {
        (
            FlexParams::new(1., FlexBasis::Length((line / 2.).px()), None),
            FlexParams::new(0., None, None).with_shrink(1.),
        )
    } else if quotes {
        (QUOTING_TITLE_SHARE.into(), 1.0.into())
    } else {
        (TITLE_SHARE.into(), 1.0.into())
    };
    listed(
        selected,
        row(
            selected,
            flex_row((
                underscored(
                    palette,
                    selected,
                    f64::from(scale),
                    // Each half marks the match it holds: a stable id, beat or speaker's id in
                    // the title, the words in the quote.
                    heading(scale, palette.muted, entry, &query),
                )
                .flex(title_share),
                // A quote's words lead in ink, with the match marked where it was found; a
                // description gives way to the title, set against the row's right edge.
                (!detail.is_empty()).then(|| {
                    flex_col((
                        quotes.then(|| {
                            match &entry.found {
                                Some(found) => {
                                    let (shown, marks) =
                                        from_marks(&detail, &found.quote, QUOTE_LEAD);
                                    found_quote(scale, shown, marks)
                                }
                                None => quote_search(
                                    scale,
                                    from_match(&detail, &query, QUOTE_LEAD),
                                    query.clone(),
                                ),
                            }
                            .single_line()
                        }),
                        // A speaker's id is what the script stores and the writer types, so it
                        // keeps the title's size and weight and is marked where it matched; a
                        // description steps down to Meta.
                        speaker.then(|| {
                            search_label(Type::Body.size(scale), detail.clone(), query.clone())
                                .single_line()
                                .colour(palette.muted)
                        }),
                        (!quotes && !speaker)
                            .then(|| one_line(detail.clone(), Type::Meta, scale, palette.muted)),
                    ))
                    .cross_axis_alignment(if quotes {
                        CrossAxisAlignment::Start
                    } else {
                        CrossAxisAlignment::End
                    })
                    .flex(detail_share)
                }),
            ))
            .cross_axis_alignment(CrossAxisAlignment::Center)
            .gap(space::TEXT.px())
            .dims(
                Dimensions::AUTO
                    .with_width(line.px())
                    .with_height(height.px()),
            ),
            move |app: &mut App| app.activate_picker(position),
        )
        // A shortcut or kind is not part of the row's name; a passage's words are.
        .disabled(!enabled)
        .prop(ActiveResult(selected))
        .accessible_label(name),
    )
}

/// Project text search lists its first hundred matches; this reaches the rest.
pub(super) fn more(scale: f32, picker: Option<&Picker>) -> Option<impl WidgetView<App> + use<>> {
    picker
        .filter(|picker| picker.total > picker.entries.len())
        .map(|_| {
            crate::presentation::text_button(scale, "Load more matches", |app: &mut App| {
                app.load_picker_matches()
            })
        })
}

/// A result's title, with the match marked. A find result's heading shortens its file and then
/// its beat, keeping the speaker whole, since the speaker is often what matched.
fn heading(
    scale: f32,
    muted: Color,
    entry: &Entry,
    query: &str,
) -> Either<impl WidgetView<App> + use<>, impl WidgetView<App> + use<>> {
    let size = Type::Control.size(scale);
    match &entry.found {
        Some(found) => Either::A(found_heading(size, found.heading(query), muted)),
        None => Either::B(search_label(size, entry.title.clone(), query.to_owned()).single_line()),
    }
}
