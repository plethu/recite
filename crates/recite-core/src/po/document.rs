use super::{PoDocument, PoEdit, PoEntry, PoEntryField};
use crate::markup::DeclaredTags;
use crate::po::parser;

impl PoDocument {
    pub fn parse(source: impl Into<String>) -> Result<Self, parser::PoParseError> {
        Self::parse_with_path("<po>", source)
    }
    pub fn parse_with_path(
        source_name: impl Into<String>,
        source: impl Into<String>,
    ) -> Result<Self, parser::PoParseError> {
        Self::parse_with_tags(source_name, source, DeclaredTags::default())
    }
    /// Parses a catalogue whose translations have to keep `tags` as well as every ASCII tag. Edits
    /// to it are held to the same tags.
    pub fn parse_with_tags(
        source_name: impl Into<String>,
        source: impl Into<String>,
        tags: DeclaredTags,
    ) -> Result<Self, parser::PoParseError> {
        parser::parse_document(source_name.into(), source.into(), tags)
    }
    /// Parses `source` as a new version of this catalogue.
    pub(super) fn reparse(&self, source: String) -> Result<Self, parser::PoParseError> {
        Self::parse_with_tags(self.source_name.clone(), source, self.tags.clone())
    }
    pub fn from_str_with_path(
        source_name: impl Into<String>,
        source: impl Into<String>,
    ) -> Result<Self, parser::PoParseError> {
        Self::parse_with_path(source_name, source)
    }
    #[must_use]
    pub fn parse_report(source: impl Into<String>) -> parser::PoParseReport {
        Self::parse_report_with_path("<po>", source)
    }
    #[must_use]
    pub fn parse_report_with_path(
        source_name: impl Into<String>,
        source: impl Into<String>,
    ) -> parser::PoParseReport {
        match Self::parse_with_path(source_name, source) {
            Ok(document) => parser::PoParseReport {
                document: Some(document),
                diagnostics: Vec::new(),
            },
            Err(error) => parser::PoParseReport {
                document: None,
                diagnostics: vec![error.diagnostic().clone()],
            },
        }
    }
    #[must_use]
    pub fn parse_with_diagnostics(
        source_name: impl Into<String>,
        source: impl Into<String>,
    ) -> parser::PoParseReport {
        Self::parse_report_with_path(source_name, source)
    }
    #[must_use]
    pub fn source_name(&self) -> &str {
        &self.source_name
    }
    #[must_use]
    pub fn source(&self) -> &str {
        &self.source
    }
    /// Retain this immutable source revision without copying its text.
    ///
    /// Edits install a new validated source; existing snapshots stay unchanged.
    #[must_use]
    pub fn source_snapshot(&self) -> super::Arc<String> {
        self.source.clone()
    }
    #[must_use]
    pub fn as_bytes(&self) -> &[u8] {
        self.source.as_bytes()
    }
    /// The tags its translations have to keep, as given to [`Self::parse_with_tags`].
    #[must_use]
    pub fn tags(&self) -> &DeclaredTags {
        &self.tags
    }
    #[must_use]
    pub fn entries(&self) -> &[PoEntry] {
        &self.entries
    }
    #[must_use]
    pub fn entry(&self, id: super::PoEntryId) -> Option<&PoEntry> {
        self.entries.get(id.index())
    }
    /// Find the unique active entry for a durable catalogue key.
    ///
    /// Parsing rejects duplicate active keys, while fuzzy and obsolete records
    /// remain available through [`Self::entries`] but never win lookup.
    #[must_use]
    pub fn find(&self, context: &str, source_text: &str) -> Option<&PoEntry> {
        self.entries.iter().find(|entry| {
            !entry.is_header()
                && !entry.is_obsolete()
                && !entry.flags().iter().any(|flag| flag == "fuzzy")
                && entry.context.as_deref() == Some(context)
                && entry.source_text == source_text
        })
    }
    #[must_use]
    pub fn headers(&self) -> &[parser::PoHeader] {
        &self.headers
    }
    /// The language the catalogue translates into, as its header has it.
    #[must_use]
    pub fn language(&self) -> Option<&str> {
        self.header("Language")
    }
    /// The gettext rule that picks between a translation's plural forms.
    #[must_use]
    pub fn plural_forms(&self) -> Option<&str> {
        self.header("Plural-Forms")
    }
    fn header(&self, key: &str) -> Option<&str> {
        self.headers
            .iter()
            .find(|header| header.key().eq_ignore_ascii_case(key))
            .map(|header| header.value().trim())
            .filter(|value| !value.is_empty())
    }
    #[must_use]
    pub fn fingerprint(&self) -> super::PoDocumentFingerprint {
        super::PoDocumentFingerprint::from_source(&self.source)
    }

    pub fn apply_edit(&mut self, edit: PoEdit) -> Result<(), PoEditError> {
        self.apply_edits([edit])
    }

    pub fn edit(&mut self, edit: PoEdit) -> Result<(), PoEditError> {
        self.apply_edit(edit)
    }
    pub fn apply_edits(
        &mut self,
        edits: impl IntoIterator<Item = PoEdit>,
    ) -> Result<(), PoEditError> {
        self.apply_updates(edits.into_iter().map(super::PoUpdate::Field))
    }
}

impl std::str::FromStr for PoDocument {
    type Err = Box<parser::PoParseError>;

    fn from_str(source: &str) -> Result<Self, Self::Err> {
        Self::parse(source).map_err(Box::new)
    }
}

impl std::fmt::Display for PoDocument {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str(&self.source)
    }
}

#[non_exhaustive]
#[derive(Clone, Debug, Eq, PartialEq, thiserror::Error)]
pub enum PoEditError {
    #[error("PO entry {0:?} does not exist")]
    EntryNotFound(super::PoEntryId),
    #[error("PO entry does not contain editable field {0:?}")]
    FieldNotFound(PoEntryField),
    #[error("PO entry has no context for a variant edit")]
    MissingContext,
    #[error("invalid PO variant `{0}`")]
    InvalidVariant(String),
    #[error("overlapping PO edits are not a single logical batch")]
    OverlappingEdits,
    #[error("edit would produce an invalid PO document: {0}")]
    InvalidDocument(parser::PoParseError),
}
