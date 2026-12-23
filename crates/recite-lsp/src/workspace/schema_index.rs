use std::fs;
use std::path::PathBuf;
use std::sync::Arc;

use lsp_types::Uri;
use recite_core::{
    Diagnostic,
    schema::{ProjectSchema, SchemaSource, load_schema_manifest_str},
};

use crate::documents::OpenDocumentStore;
use crate::paths::file_path_to_uri;
use crate::summary::SchemaSummary;

mod io;
use io::{schema_io_diagnostic, schema_kind, schema_unavailable_diagnostic};
mod lifecycle;

#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) struct SchemaIndex {
    uri: Option<Uri>,
    configured_uri: Option<Uri>,
    configured_path: Option<PathBuf>,
    path: Option<PathBuf>,
    kind: SchemaKind,
    active_version: Option<i32>,
    summary: Option<Arc<SchemaSummary>>,
    schema: Option<Arc<ProjectSchema>>,
    source: Option<Arc<SchemaSource>>,
    diagnostics: Arc<[Diagnostic]>,
    text: Option<Arc<str>>,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum SchemaKind {
    Toml,
    Json,
    Unknown,
}

impl SchemaIndex {
    pub(crate) fn empty() -> Self {
        Self {
            uri: None,
            configured_uri: None,
            configured_path: None,
            path: None,
            kind: SchemaKind::Unknown,
            active_version: None,
            summary: None,
            schema: None,
            source: None,
            diagnostics: Arc::default(),
            text: None,
        }
    }

    pub(super) fn load(path: Option<PathBuf>) -> Self {
        Self::load_reusing(path, None)
    }

    fn load_reusing(path: Option<PathBuf>, previous: Option<&Self>) -> Self {
        let Some(path) = path else {
            return Self {
                uri: None,
                configured_uri: None,
                configured_path: None,
                path: None,
                kind: SchemaKind::Unknown,
                active_version: None,
                summary: None,
                schema: None,
                source: None,
                diagnostics: Arc::default(),
                text: None,
            };
        };
        let declared_path = path.clone();
        let kind = schema_kind(&declared_path);
        let configured_uri = file_path_to_uri(&declared_path);
        let path = fs::canonicalize(&declared_path).unwrap_or(path);
        let uri = configured_uri.clone().or_else(|| file_path_to_uri(&path));
        let display_path = path.display().to_string();
        let text = match recite_core::read_text(&path) {
            Ok(source) => source,
            Err(error) => {
                return Self {
                    uri,
                    configured_uri: configured_uri.or_else(|| file_path_to_uri(&path)),
                    configured_path: Some(declared_path),
                    path: Some(path),
                    kind,
                    active_version: None,
                    summary: None,
                    schema: None,
                    source: None,
                    diagnostics: schema_io_diagnostic(display_path, &error).into(),
                    text: None,
                };
            }
        };

        // Always resolve and read again: disk edits and retargeted aliases must
        // remain visible even without a watcher notification. Reuse only the
        // parse of identical bytes at the same source identity.
        if let Some(previous) = previous.filter(|previous| {
            previous.active_version.is_none()
                && previous.path.as_ref() == Some(&path)
                && previous.configured_path.as_ref() == Some(&declared_path)
                && previous.kind == kind
                && previous.text.as_deref() == Some(text.as_str())
        }) {
            let mut index = previous.clone();
            index.uri = uri;
            index.configured_uri = configured_uri;
            return index;
        }
        let mut index = Self::from_text(path, kind, &text);
        index.uri = uri;
        index.configured_uri = configured_uri;
        index.configured_path = Some(declared_path);
        index
    }

    fn from_text(path: PathBuf, kind: SchemaKind, text: &str) -> Self {
        let display_path = path.display().to_string();
        let (schema, source, summary, diagnostics) = match kind {
            SchemaKind::Toml => {
                let report = SchemaSource::load_str(display_path, text);
                let summary = report.source.as_ref().map(SchemaSummary::from_source);
                let schema = report.source.as_ref().map(|source| source.schema().clone());
                (schema, report.source, summary, report.diagnostics)
            }
            SchemaKind::Json => {
                let report = load_schema_manifest_str(display_path, text);
                let summary = report.schema.as_ref().map(SchemaSummary::from_schema);
                (report.schema, None, summary, report.diagnostics)
            }
            SchemaKind::Unknown => (
                None,
                None,
                None,
                schema_unavailable_diagnostic(display_path),
            ),
        };
        Self {
            uri: file_path_to_uri(&path),
            configured_uri: file_path_to_uri(&path),
            configured_path: Some(path.clone()),
            path: Some(path),
            kind,
            active_version: None,
            summary: summary.map(Arc::new),
            schema: schema.map(Arc::new),
            source: source.map(Arc::new),
            diagnostics: diagnostics.into(),
            text: Some(Arc::from(text)),
        }
    }

    pub(crate) fn overlay_for_open(&self, uri: Uri, text: &str, version: i32) -> Self {
        let Some(path) = self.path.clone() else {
            return self.clone();
        };
        let mut overlay = if self.text.as_deref() == Some(text) {
            self.clone()
        } else {
            Self::from_text(path, self.kind, text)
        };
        // The live owner is the exact URI whose text and version are being
        // parsed.  The configured URI remains available as the saved-state
        // authority and is restored when the final owner closes.
        overlay.uri = Some(uri);
        overlay.active_version = Some(version);
        overlay.configured_uri.clone_from(&self.configured_uri);
        overlay.configured_path.clone_from(&self.configured_path);
        overlay
    }

    pub(super) fn overlay_for_open_documents(&self, documents: &OpenDocumentStore) -> Option<Self> {
        // URI aliases identify one schema target.  The open-document store is
        // URI ordered, so selecting its first matching document gives the
        // target one deterministic live owner without manufacturing an
        // "unavailable" schema merely because a second alias is open.
        let document = documents
            .documents()
            .find(|document| self.matches_uri(&document.identity().uri))?;
        Some(self.overlay_for_open(
            document.identity().uri.clone(),
            document.text(),
            document.version(),
        ))
    }

    pub(crate) fn base(&self) -> Self {
        Self::load_reusing(self.configured_path.clone(), Some(self))
    }

    pub(crate) fn summary(&self) -> Option<&SchemaSummary> {
        self.summary.as_deref()
    }

    pub(crate) fn schema(&self) -> Option<&ProjectSchema> {
        self.schema.as_deref()
    }

    pub(crate) fn matches_uri(&self, uri: &Uri) -> bool {
        self.uri
            .as_ref()
            .is_some_and(|schema_uri| schema_uri == uri)
            || self
                .configured_uri
                .as_ref()
                .is_some_and(|schema_uri| schema_uri == uri)
            || self.path_matches_uri(uri)
    }

    pub(crate) fn code_action_document(
        &self,
        encoding: crate::position::PositionEncoding,
    ) -> Option<crate::features::SchemaCodeActionDocument> {
        let version = self.active_version?;
        let source = self.source.as_deref()?;
        Some(crate::features::SchemaCodeActionDocument {
            uri: self.uri.clone()?,
            text: self.text.as_deref()?.to_owned(),
            encoding,
            summary: self.summary()?.clone(),
            source: source.clone(),
            version,
        })
    }
}

#[cfg(test)]
mod tests;
