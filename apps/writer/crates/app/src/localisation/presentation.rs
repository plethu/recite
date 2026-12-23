//! Prepare bounded catalogue presentation on the worker.
pub use super::slot::Owner;
use super::*;
use recite_writer_model::Passage;
use recite_writer_session::PageIndex;
use recite_writer_session::localisation::{
    context_data, navigation::Destination as SourceDestination,
};

pub struct Presentation {
    pub(crate) queue: Queue,
    pub(crate) entry: Option<Entry>,
    pub(crate) message: &'static str,
}
/// The most entries the queue lists at once; a search narrows a larger catalogue.
pub const QUEUE_ROWS: usize = 200;
/// Where an entry's line is, in words: its scene and beat, or for a variant whose line has moved,
/// the beat it was written in and which variant it is. Never a bare context id.
fn caption(entry: &recite_core::po::PoEntry, passages: &[Passage]) -> String {
    if let Some(destination) = SourceDestination::resolve(entry, passages) {
        return destination.caption();
    }
    let context = entry.context().unwrap_or_default();
    let (anchor, variant) = context.split_once('&').unwrap_or((context, ""));
    let beat = passages
        .iter()
        .find(|passage| passage.id == anchor)
        .map(|passage| passage.section.clone());
    match (beat, variant.is_empty()) {
        (Some(beat), true) => beat,
        (Some(beat), false) => format!("{beat} · {variant} variant"),
        (None, false) => format!("{variant} variant"),
        (None, true) => "Catalogue entry".to_owned(),
    }
}
pub(super) fn describe(
    owner: &Owner,
    query: &Query,
    selected: Option<PoEntryId>,
    passages: Option<&Arc<[Passage]>>,
) -> Result<Presentation, String> {
    let catalogue = &owner.catalogue;
    let index = catalogue.queue_index(passages);
    let mut matches = index.matching_entries(
        catalogue,
        &query.text.trim().to_lowercase(),
        query.filter == Filter::Attention,
    )?;
    if query.filter == Filter::Unsaved {
        matches.retain(|id| catalogue.changed(*id));
    }
    let rows = matches
        .iter()
        .take(QUEUE_ROWS)
        .filter_map(|id| {
            let entry = catalogue.document.entry(*id)?;
            Some(Row {
                id: *id,
                source: entry.source_text().chars().take(160).collect(),
                caption: caption(
                    entry,
                    passages.map(|passages| &**passages).unwrap_or_default(),
                )
                .chars()
                .take(160)
                .collect(),
                status: TranslationStatus::entry_label(catalogue, *id),
                translation: catalogue
                    .forms(*id)
                    .next()
                    .unwrap_or_default()
                    .chars()
                    .take(160)
                    .collect(),
            })
        })
        .collect();
    let entry = selected.and_then(|id| {
        describe_entry(
            owner,
            id,
            passages.map(|passages| &**passages).unwrap_or_default(),
        )
    });
    Ok(Presentation {
        queue: Queue {
            rows,
            total: matches.len(),
        },
        entry,
        message: "Catalogue ready. Drafts stay in Writer until you Save.",
    })
}
fn describe_entry(owner: &Owner, id: PoEntryId, passages: &[Passage]) -> Option<Entry> {
    let catalogue = &owner.catalogue;
    let entry = catalogue.document.entry(id)?;
    let details = catalogue.entry_details(id)?;
    let rule = details.plural.rule().map(text::pages).unwrap_or_default();
    Some(Entry {
        key: EntryKey {
            catalogue: owner.identity.clone(),
            id,
        },
        source: text::pages(&context_data::source(entry)),
        context: context_data::Nearby::new(&catalogue.document)
            .lines_for(entry)
            .into_iter()
            .flat_map(|line| {
                text::pages(&line.text)
                    .into_iter()
                    .map(move |text| context_data::NearbyLine {
                        speaker: line.speaker.clone(),
                        text,
                    })
            })
            .collect(),
        source_page: PageIndex::FIRST,
        context_page: PageIndex::FIRST,
        form_page: PageIndex::FIRST,
        details,
        wording_page: PageIndex::FIRST,
        source_location: SourceDestination::resolve(entry, passages)
            .map(|destination| destination.caption().chars().take(160).collect()),
        rule: PluralRuleView {
            pages: rule,
            page: PageIndex::FIRST,
            expanded: false,
        },
    })
}
