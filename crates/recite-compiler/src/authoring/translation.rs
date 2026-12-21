//! Lines and choices a project's catalogues don't translate, or translate from earlier wording.
//!
//! These are kept out of a snapshot's own diagnostics: writing a line is never an error because
//! nobody has translated it yet.

use std::collections::BTreeSet;

use recite_core::diagnostic_contracts::arguments::{BlockCountLanguages, Languages};
use recite_core::diagnostic_contracts::translation as contracts;
use recite_core::po::{PoAttention, PoReviewState, PoStatusIndex, PotEntry};
use recite_core::{Diagnostic, DiagnosticSeverity, SourcePosition, SourceSpan};

use crate::pot::block_entries;

/// Entries a finding points to. The rest are only counted.
const POINTED_TO: usize = 10;

/// One dialogue catalogue, under the name its findings give it.
#[derive(Clone, Debug)]
pub struct TranslationCatalog {
    language: String,
    status: PoStatusIndex,
}

impl TranslationCatalog {
    /// Names the catalogue by its `Language` header, or by `file` when it has none.
    #[must_use]
    pub fn new(file: &str, status: PoStatusIndex) -> Self {
        let language = status
            .document()
            .headers()
            .iter()
            .find(|header| header.key().eq_ignore_ascii_case("Language"))
            .map(|header| header.value().trim())
            .filter(|language| !language.is_empty())
            .unwrap_or(file)
            .to_owned();
        Self { language, status }
    }

    /// Whether `entry` has no translation, or one made from earlier wording. A translation still
    /// waiting for review is the translator's business, so it doesn't count.
    fn lacks(&self, entry: &PotEntry) -> bool {
        self.status
            .attention(
                &entry.context,
                &entry.source_text,
                entry.plural_source_text.as_deref(),
            )
            .any(|(_, attention)| {
                matches!(
                    attention,
                    PoAttention::Missing
                        | PoAttention::Review(
                            PoReviewState::Untranslated | PoReviewState::SourceChanged
                        )
                )
            })
    }
}

/// One finding on the header of each block with text that some of `catalogs` lack.
#[must_use]
pub fn untranslated_blocks<'a>(
    key: &str,
    source: &str,
    catalogs: impl IntoIterator<Item = &'a TranslationCatalog>,
) -> Vec<Diagnostic> {
    let catalogs = catalogs.into_iter().collect::<Vec<_>>();
    if catalogs.is_empty() {
        return Vec::new();
    }
    let file = recite_parser::lower_source_file(key, source).source_file;
    file.blocks
        .iter()
        .filter_map(|block| {
            let mut languages = BTreeSet::new();
            let mut related = Vec::new();
            let mut count = 0;
            for entry in block_entries(&file, block) {
                let lacking = catalogs
                    .iter()
                    .filter(|catalog| catalog.lacks(&entry))
                    .map(|catalog| catalog.language.as_str())
                    .collect::<BTreeSet<_>>();
                if lacking.is_empty() {
                    continue;
                }
                count += 1;
                if related.len() < POINTED_TO
                    && let Some(at) = &entry.reference
                    && let Ok(position) = SourcePosition::new(at.line, at.column)
                {
                    related.push(contracts::ENTRY_RELATED.related(
                        SourceSpan::point(key, position),
                        Languages {
                            languages: list(&lacking),
                        },
                    ));
                }
                languages.extend(lacking);
            }
            (count > 0).then(|| {
                let (block_id, languages) = (block.id.to_string(), list(&languages));
                contracts::BLOCK
                    .diagnostic(
                        DiagnosticSeverity::Information,
                        format!("{count} line(s) or choice(s) in block `{block_id}` need translating: {languages}"),
                        block.span.clone(),
                        BlockCountLanguages {
                            block: block_id,
                            count,
                            languages,
                        },
                    )
                    .with_related_presentations(related)
            })
        })
        .collect()
}

fn list(languages: &BTreeSet<&str>) -> String {
    languages.iter().copied().collect::<Vec<_>>().join(", ")
}
