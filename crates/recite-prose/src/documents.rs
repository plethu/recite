//! Findings for documents that are checked again after each edit.

use std::collections::BTreeMap;
use std::sync::{Arc, Mutex, PoisonError};

use recite_parser::{ProsePiece, ProsePieceKind, ProseText};

use crate::{EngineFinding, ProseChecker, ProseEngine, ProseFinding};

/// Clients don't say when a document closes, so past this many the store is emptied.
const MAX_DOCUMENTS: usize = 256;

/// The latest findings for each document an authoring client has open. After an edit, only the
/// passages that changed go to the engine.
#[derive(Default)]
pub struct ProseDocuments {
    documents: BTreeMap<String, Document>,
}

struct Document {
    source: String,
    checker: Arc<Mutex<ProseChecker>>,
    passages: Passages,
    findings: Arc<[ProseFinding]>,
}

impl std::fmt::Debug for ProseDocuments {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("ProseDocuments")
            .field("documents", &self.documents.len())
            .finish_non_exhaustive()
    }
}

impl ProseDocuments {
    /// The findings [`ProseChecker::check`] gives for `source`. `document` identifies the document
    /// between calls, and `path` labels the diagnostics. Another checker starts afresh.
    pub fn check(
        &mut self,
        document: &str,
        path: &str,
        source: &str,
        checker: &Arc<Mutex<ProseChecker>>,
    ) -> Arc<[ProseFinding]> {
        let previous = self
            .documents
            .remove(document)
            .filter(|previous| Arc::ptr_eq(&previous.checker, checker));
        let current = match previous {
            Some(unchanged) if unchanged.source == source => unchanged,
            previous => {
                let mut known = previous.map_or_else(Passages::default, |edited| edited.passages);
                let mut passages = Passages::default();
                let findings = checker
                    .lock()
                    .unwrap_or_else(PoisonError::into_inner)
                    .check_with(path, source, |engine, text| {
                        passages.findings(&mut known, engine, text)
                    });
                Document {
                    source: source.to_owned(),
                    checker: checker.clone(),
                    passages,
                    findings: findings.into(),
                }
            }
        };
        let findings = current.findings.clone();
        if self.documents.len() >= MAX_DOCUMENTS {
            self.documents.clear();
        }
        self.documents.insert(document.to_owned(), current);
        findings
    }
}

/// What an engine may base its findings on.
#[derive(Eq, Ord, PartialEq, PartialOrd)]
struct Passage {
    text: String,
    /// Start and end bytes in `text`.
    placeholders: Vec<(usize, usize)>,
}

impl Passage {
    fn new(text: &ProseText) -> Self {
        Self {
            text: text.as_str().to_owned(),
            placeholders: text
                .pieces()
                .iter()
                .filter(|piece| piece.kind() == ProsePieceKind::Placeholder)
                .map(ProsePiece::text_range)
                .map(|range| (range.start, range.end))
                .collect(),
        }
    }
}

/// The engine's findings for each passage of one document.
#[derive(Default)]
struct Passages(BTreeMap<Passage, Vec<EngineFinding>>);

impl Passages {
    /// Takes the findings from `known`, or asks the engine for a passage neither has.
    fn findings(
        &mut self,
        known: &mut Self,
        engine: &mut dyn ProseEngine,
        text: &ProseText,
    ) -> Vec<EngineFinding> {
        let passage = Passage::new(text);
        if let Some(findings) = self.0.get(&passage) {
            return findings.clone();
        }
        let findings = known
            .0
            .remove(&passage)
            .unwrap_or_else(|| engine.check(text));
        self.0.insert(passage, findings.clone());
        findings
    }
}
