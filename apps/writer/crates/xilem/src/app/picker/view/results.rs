//! One 32px line per result: the title on the left, its shortcut or description as Meta on the
//! right, and the active result marked by the row's `selected` state. A row that quotes the
//! script, a passage or a project match, sets the words in the Quote role in ink, half the row,
//! since they are what the writer recognises.
use super::*;
use crate::presentation::Type;
use crate::presentation::marks::underscored;
use crate::presentation::row::{listed, row};
use crate::presentation::sheet_text::one_line;
use recite_writer_app::presentation::emphasis::from_match;
use xilem::accessibility::Accessibility;
use xilem::masonry::layout::Dim;
use xilem::masonry::properties::Dimensions;
use xilem::view::FlexParams;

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
    active: usize,
    width: f64,
) -> impl WidgetView<App> + use<> {
    let scale = crate::presentation::scale(&app.preferences.config.writer);
    let palette = &app.theme.palette;
    let query = app
        .picker
        .as_ref()
        .map_or_else(String::new, |picker| picker.query.clone());
    let selected = position == active;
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
    // A find result's speaker, a quote's words and a speaker's id are part of what the row says,
    // so its name carries them, each set apart.
    let title = match &entry.speaker {
        Some(speaker) => format!("{} · {speaker}", entry.title),
        None => entry.title.clone(),
    };
    let name = if quotes && !detail.is_empty() {
        format!("{title}, {detail}")
    } else if matches!(entry.item, Item::Speaker(_)) && !entry.detail.is_empty() {
        format!("{title}, {}", entry.detail)
    } else {
        title
    };
    // The row's padding and border either side, so the line fills the row; one Control line
    // tall, so every result is one 32px row.
    let line = width - 2. * crate::presentation::control_inset(scale);
    let height = f64::from(Type::Control.metrics().1 * scale);
    listed(
        selected,
        row(
            selected,
            flex_row((
                underscored(
                    palette,
                    selected,
                    f64::from(scale),
                    // Each half marks the match it holds: a stable id, beat or speaker in the
                    // title, the words in the quote.
                    heading(scale, entry, &query),
                )
                .flex(if quotes {
                    QUOTING_TITLE_SHARE
                } else {
                    TITLE_SHARE
                }),
                // A quote's words lead in ink, with the match marked where it was found; a
                // description gives way to the title, set against the row's right edge.
                (!detail.is_empty()).then(|| {
                    flex_col((
                        quotes.then(|| {
                            let shown = from_match(&detail, &query, QUOTE_LEAD);
                            quote_search(scale, shown, query).single_line()
                        }),
                        (!quotes).then(|| {
                            // A speaker's id is what the script stores and the writer types, so it
                            // keeps the title's size and weight; a description steps down to Meta.
                            let role = if matches!(entry.item, Item::Speaker(_)) {
                                Type::Body
                            } else {
                                Type::Meta
                            };
                            one_line(detail, role, scale, palette.muted)
                        }),
                    ))
                    .cross_axis_alignment(if quotes {
                        CrossAxisAlignment::Start
                    } else {
                        CrossAxisAlignment::End
                    })
                    .flex(1.)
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

/// A result's title, with the match marked. A find result's location gives way to its speaker,
/// which is often what matched, so the row shortens the location and keeps the speaker whole.
fn heading(scale: f32, entry: &Entry, query: &str) -> impl WidgetView<App> + use<> {
    let size = Type::Control.size(scale);
    let title = search_label(size, entry.title.clone(), query.to_owned()).single_line();
    // A location shortened beside a speaker ends where its space does, not after a whole word,
    // so no gap opens before the speaker.
    let title = if entry.speaker.is_some() {
        title.breaking_anywhere()
    } else {
        title
    };
    flex_row((
        title.flex(FlexParams::new(0., None, None).with_shrink(1.)),
        entry.speaker.as_ref().map(|speaker| {
            search_label(size, format!("· {speaker}"), query.to_owned()).single_line()
        }),
    ))
    .gap(space::UNIT.px())
    // As tall as its words, as the title alone is: a row fills the height it is offered, which
    // would set the selected row's underscore lower.
    .dims(Dimensions::AUTO.with_height(Dim::MaxContent))
}
