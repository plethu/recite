use super::*;
use recite_writer_model::SpeakerNames;
use recite_writer_session::localisation::{
    catalogue::RefreshPreview,
    refresh::changes::{Change, Kind},
};
use std::collections::BTreeSet;
use std::sync::Arc;

/// A reviewed source refresh: one row per changed entry, each accepted unless kept, its diff
/// open under it on request.
pub struct Refresh {
    pub preview: Arc<RefreshPreview>,
    pub rows: Vec<Update>,
    /// The contexts of the entries kept as they are when the updates are applied.
    pub kept: BTreeSet<String>,
    /// The rows whose diff is open under them.
    pub open: BTreeSet<UpdateIndex>,
}
/// A changed entry, by its row in the review.
#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub struct UpdateIndex(usize);
impl UpdateIndex {
    pub const fn new(index: usize) -> Self {
        Self(index)
    }
    /// The update a link's page names: the first page names none.
    pub(super) fn from_page(page: PageIndex) -> Option<Self> {
        page.index().checked_sub(1).map(Self)
    }
    pub(super) const fn page(self) -> PageIndex {
        PageIndex::new(self.0 + 1)
    }
    pub(super) fn of(self, rows: &[Update]) -> Option<&Update> {
        rows.get(self.0)
    }
}
/// One changed entry: what changed, where, and what a translator keeps with it.
pub struct Update {
    /// The source file the entry comes from: rows from one file share its heading.
    pub file: String,
    /// The entry's source line, as one line, and what happened to it ("New", "Changed").
    pub excerpt: String,
    pub kind: &'static str,
    /// The entry's beat and speaker.
    pub beat: String,
    pub source: ComparisonRow,
    pub detail: Option<String>,
    pub context: String,
}
impl Refresh {
    pub fn new(preview: RefreshPreview, speakers: &SpeakerNames) -> Self {
        let rows = preview
            .changes
            .iter()
            .map(|change| update(change, speakers))
            .collect();
        Self {
            preview: Arc::new(preview),
            rows,
            kept: BTreeSet::new(),
            open: BTreeSet::new(),
        }
    }
    /// Whether the entry in `row` keeps its record rather than taking the update.
    pub fn is_kept(&self, row: UpdateIndex) -> bool {
        row.of(&self.rows)
            .is_some_and(|update| self.kept.contains(&update.context))
    }
}
/// The most of one text a row's diff shows; the PO file keeps all of it.
const SHOWN_CHARS: usize = 1_000;
fn bounded(text: &str) -> String {
    let mut shown: String = text.chars().take(SHOWN_CHARS).collect();
    if shown.len() < text.len() {
        shown.push('…');
    }
    shown
}
/// The non-empty `parts`, in order, as one caption.
fn phrases<'a>(parts: impl IntoIterator<Item = &'a str>) -> String {
    parts
        .into_iter()
        .filter(|part| !part.is_empty())
        .collect::<Vec<_>>()
        .join(" · ")
}
fn update(change: &Change, speakers: &SpeakerNames) -> Update {
    let kind = match change.kind {
        Kind::Added => "New",
        Kind::Changed => "Changed",
        Kind::Removed => "Removed",
    };
    let speaker = change.speaker.as_deref().map_or("", |id| speakers.name(id));
    let beat = phrases([change.beat.as_str(), speaker]);
    let caption: String = phrases([change.file.as_str(), beat.as_str()])
        .chars()
        .take(160)
        .collect();
    let mut details = Vec::new();
    if !change.translation.is_empty() {
        details.push(format!("Retained translation\n{}", change.translation));
    }
    if !change.notes.is_empty() {
        details.push(format!("Translator notes\n{}", change.notes.join("\n")));
    }
    if !change.nearby.is_empty() {
        let lines = change.nearby.iter().map(|line| match &line.speaker {
            Some(id) => format!("{}\n{}", speakers.name(id), line.text),
            None => line.text.clone(),
        });
        details.push(format!(
            "Nearby source\n{}",
            lines.collect::<Vec<_>>().join("\n")
        ));
    }
    let excerpt = change
        .new
        .as_deref()
        .or(change.old.as_deref())
        .and_then(|text| text.lines().find(|line| !line.trim().is_empty()))
        .unwrap_or_default()
        .chars()
        .take(160)
        .collect();
    Update {
        file: change.file.clone(),
        excerpt,
        kind,
        beat,
        source: ComparisonRow {
            caption: format!("{kind} · {caption}"),
            before: change.old.as_deref().map(bounded),
            after: change.new.as_deref().map(bounded),
        },
        detail: (!details.is_empty()).then(|| bounded(&details.join("\n\n"))),
        context: change.context.clone(),
    }
}
impl Writer {
    pub fn review_catalogue_sources(&mut self) {
        self.source_catalogue_action(work::SourceAction::Review);
    }
    pub fn apply_catalogue_sources(&mut self) {
        if let Some(refresh) = &self.localisation.refresh {
            self.source_catalogue_action(work::SourceAction::Apply(
                refresh.preview.clone(),
                refresh.kept.clone(),
            ));
        }
    }
    /// Accept the update in `row` (the default) or keep its entry as it is.
    pub fn keep_source_update(&mut self, row: UpdateIndex, keep: bool) {
        if let Some(refresh) = &mut self.localisation.refresh
            && let Some(update) = row.of(&refresh.rows)
        {
            let context = update.context.clone();
            if keep {
                refresh.kept.insert(context);
            } else {
                refresh.kept.remove(&context);
            }
        }
    }
    /// Open or close the diff under the update in `row`.
    pub fn toggle_source_update(&mut self, row: UpdateIndex) {
        if let Some(refresh) = &mut self.localisation.refresh
            && !refresh.open.remove(&row)
        {
            refresh.open.insert(row);
        }
    }
}

#[cfg(test)]
mod tests;
