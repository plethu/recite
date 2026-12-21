use lsp_types::{
    CodeActionParams, CodeActionResponse, CompletionResponse, GotoDefinitionResponse, Hover,
    Location, Position, PrepareRenameResponse, Uri, WorkspaceEdit,
};
use recite_compiler::authoring::{CancellationToken, DocumentLayer, StableIdTarget};
use recite_core::{DocumentKey, StableId};

use super::{
    LspWorkspace, RenameRefusal, document_key_for_identity, document_key_for_open,
    document_key_for_saved,
};
use crate::documents::OpenDocument;
use crate::edit_projection::EditDocument;
use crate::features;
use crate::position::indexed_lsp_position_to_source;
use crate::summary::FileSummary;

impl LspWorkspace {
    pub(crate) fn completion_with_control(
        &self,
        uri: &Uri,
        position: Position,
        trigger: Option<&str>,
        control: &CancellationToken,
    ) -> Option<CompletionResponse> {
        control.checkpoint().ok()?;
        self.documents.document(uri)?;
        if let Some(fixture) = self.open_fixture(uri) {
            return self.fixture_completion(&fixture, position, control);
        }
        let (partition, key) = self.source_document(uri)?;
        let kernel = self.partition(&partition)?.kernel.snapshot().query(control);
        features::completion(
            position,
            trigger,
            Some(&key),
            &kernel,
            self.effective_schema_for_partition(&partition)
                .as_ref()
                .and_then(|schema| schema.summary()),
            &self.ui_catalog,
            self.encoding,
        )
    }

    pub(crate) fn hover_with_control(
        &self,
        uri: &Uri,
        position: Position,
        control: &CancellationToken,
    ) -> Option<Hover> {
        control.checkpoint().ok()?;
        self.documents.document(uri)?;
        if let Some(fixture) = self.open_fixture(uri) {
            return self.fixture_hover(&fixture, position, control);
        }
        let (partition, key) = self.source_document(uri)?;
        let kernel = self.partition(&partition)?.kernel.snapshot().query(control);
        features::hover(
            position,
            &key,
            &kernel,
            self.effective_schema_for_partition(&partition)
                .as_ref()
                .and_then(|schema| schema.summary()),
            &self.ui_catalog,
            self.encoding,
        )
    }

    pub(crate) fn definition_with_control(
        &self,
        uri: &Uri,
        position: Position,
        control: &CancellationToken,
    ) -> Option<GotoDefinitionResponse> {
        control.checkpoint().ok()?;
        if let Some(fixture) = self.open_fixture(uri) {
            return self.fixture_definition(&fixture, position, control);
        }
        let (partition, key) = self.source_document(uri)?;
        let source = self
            .partition(&partition)?
            .kernel
            .snapshot()
            .document(&key)?;
        let position =
            indexed_lsp_position_to_source(source.source_index(), position, self.encoding)?;
        let partition_state = self.partition(&partition)?;
        features::definition(
            &key,
            position,
            &partition_state.kernel.snapshot().query(control),
            |key| self.uri_for_document_key(&partition, key),
            self.encoding,
        )
    }

    pub(crate) fn references_with_control(
        &self,
        uri: &Uri,
        position: Position,
        include_declaration: bool,
        control: &CancellationToken,
    ) -> Option<Vec<Location>> {
        control.checkpoint().ok()?;
        if let Some(fixture) = self.open_fixture(uri) {
            let id = fixture.choice_at(position, self.encoding)?.id.clone();
            return self.stable_id_references(
                &fixture.partition,
                &StableIdTarget::Id(StableId::new(id).ok()?),
                include_declaration,
                control,
            );
        }
        let (partition, key) = self.source_document(uri)?;
        let source = self
            .partition(&partition)?
            .kernel
            .snapshot()
            .document(&key)?;
        let position =
            indexed_lsp_position_to_source(source.source_index(), position, self.encoding)?;
        let partition_state = self.partition(&partition)?;
        features::references(
            &key,
            position,
            include_declaration,
            &partition_state.kernel.snapshot().query(control),
            |key| self.uri_for_document_key(&partition, key),
            self.encoding,
        )
        .or_else(|| {
            self.stable_id_references(
                &partition,
                &StableIdTarget::position(key.clone(), position),
                include_declaration,
                control,
            )
        })
    }

    pub(crate) fn prepare_rename_with_control(
        &self,
        uri: &Uri,
        position: Position,
        control: &CancellationToken,
    ) -> Option<PrepareRenameResponse> {
        control.checkpoint().ok()?;
        if let Some(fixture) = self.open_fixture(uri) {
            return self.prepare_fixture_rename(&fixture, position, control);
        }
        let (partition, key) = self.source_document(uri)?;
        let source = self
            .partition(&partition)?
            .kernel
            .snapshot()
            .document(&key)?;
        let position =
            indexed_lsp_position_to_source(source.source_index(), position, self.encoding)?;
        self.prepare_stable_id_rename(&partition, &key, position, control)
            .or_else(|| {
                features::prepare_rename(
                    &key,
                    position,
                    &self.partition(&partition)?.kernel.snapshot().query(control),
                    self.encoding,
                )
            })
    }

    /// Renames the stable ID or block symbol at `position`. A refusal carries
    /// a localised reason for the client; `Ok(None)` means nothing to rename.
    pub(crate) fn rename_with_control(
        &self,
        uri: &Uri,
        position: Position,
        new_name: &str,
        control: &CancellationToken,
    ) -> Result<Option<WorkspaceEdit>, RenameRefusal> {
        if control.checkpoint().is_err() {
            return Ok(None);
        }
        if let Some(fixture) = self.open_fixture(uri) {
            return match fixture
                .choice_at(position, self.encoding)
                .and_then(|choice| StableId::new(choice.id.clone()).ok())
            {
                Some(id) => self
                    .stable_id_rename(
                        &fixture.partition,
                        &StableIdTarget::Id(id),
                        new_name,
                        control,
                    )
                    .unwrap_or(Ok(None)),
                None => Ok(None),
            };
        }
        let Some((partition, key)) = self.source_document(uri) else {
            return Ok(None);
        };
        let Some(partition_state) = self.partition(&partition) else {
            return Ok(None);
        };
        let Some(source) = partition_state.kernel.snapshot().document(&key) else {
            return Ok(None);
        };
        let Some(position) =
            indexed_lsp_position_to_source(source.source_index(), position, self.encoding)
        else {
            return Ok(None);
        };
        if let Some(result) = self.stable_id_rename(
            &partition,
            &StableIdTarget::position(key.clone(), position),
            new_name,
            control,
        ) {
            return result;
        }
        let documents = self.navigation_documents(&partition);
        Ok(features::rename(
            &key,
            position,
            new_name,
            &partition_state.kernel.snapshot().query(control),
            &documents,
        ))
    }

    pub(crate) fn code_action_with_control(
        &self,
        params: &CodeActionParams,
        control: &CancellationToken,
    ) -> Option<CodeActionResponse> {
        control.checkpoint().ok()?;
        let partition = self.query_partition_for_uri(&params.text_document.uri)?;
        let partition_state = self.partition(&partition)?;
        let documents = self.code_action_documents(&partition);
        // Schema edits are only safe against an unambiguous, versioned open
        // TOML owner.  Closed/saved evidence has no protocol precondition.
        let schema = self.effective_schema_for_partition(&partition);
        let schema_summary = schema.as_ref().and_then(|schema| schema.summary());
        let schema_document = schema
            .as_ref()
            .and_then(|schema| schema.code_action_document(self.encoding));
        let actions = features::code_action(
            params,
            &partition_state.kernel.snapshot().query(control),
            &documents,
            schema_document,
            schema_summary,
            &|| super::formatting::project_indent(&params.text_document.uri).ok(),
            &self.ui_catalog,
        );
        control.checkpoint().ok()?;
        let prose = self.prose_code_actions(params);
        match actions {
            Some(mut actions) => {
                actions.extend(prose);
                Some(actions)
            }
            None if prose.is_empty() => None,
            None => Some(prose),
        }
    }

    pub(super) fn open_dialogue(&self, uri: &Uri) -> Option<&OpenDocument> {
        self.documents
            .document(uri)
            .filter(|document| !document.is_toml())
    }

    pub(super) fn navigation_documents(
        &self,
        partition: &str,
    ) -> Vec<features::NavigationDocument<'_>> {
        let Some(snapshot) = self.partition(partition).map(|p| p.kernel.snapshot()) else {
            return Vec::new();
        };
        snapshot
            .documents()
            .iter()
            .filter_map(|document| {
                let uri = self.uri_for_document_key(partition, document.key())?;
                Some(features::NavigationDocument {
                    uri,
                    key: document.key(),
                    text: document.source_text(),
                    layer: document.layer(),
                    version: document.version(),
                    encoding: self.encoding,
                })
            })
            .collect()
    }

    pub(super) fn source_document(&self, uri: &Uri) -> Option<(String, DocumentKey)> {
        let (partition, key, text) = if let Some(document) = self.documents.document(uri) {
            (
                self.partition_id_for_open(document)?,
                document_key_for_open(document)?,
                document.text(),
            )
        } else {
            let document = self.query_saved_document(uri)?;
            (
                self.partition_id_for_saved(document)?,
                document_key_for_saved(document)?,
                document.text.as_ref(),
            )
        };
        let source = self
            .partition(&partition)?
            .kernel
            .snapshot()
            .document(&key)?;
        // Aliases can have independent buffers and versions. Coordinates may
        // use the canonical owner's index only when its bytes match this URI.
        // Shared source allocations avoid the byte scan; independent buffers
        // still require exact bytes.
        let indexed_text = source.source_text();
        (std::ptr::eq(text, indexed_text) || text == indexed_text).then_some((partition, key))
    }

    pub(super) fn uri_for_document_key(&self, partition: &str, key: &DocumentKey) -> Option<&Uri> {
        let document = self.partition(partition)?.kernel.snapshot().document(key)?;
        match document.layer() {
            DocumentLayer::Open => self.partition(partition)?.open_owners.get(key),
            DocumentLayer::Saved => self.query_saved_uri(partition, key),
            _ => None,
        }
    }

    fn code_action_documents(&self, partition: &str) -> Vec<features::CodeActionDocument<'_>> {
        let Some(compiler_snapshot) = self.partition(partition).map(|p| p.kernel.snapshot()) else {
            return Vec::new();
        };
        self.snapshot
            .summaries()
            .iter()
            .filter_map(|summary| {
                if self.query_partition_for_uri(summary.uri()).as_deref() != Some(partition)
                    || self.query_is_schema(summary.uri())
                {
                    return None;
                }
                let key = document_key_for_identity(&summary.identity)?;
                let source = compiler_snapshot.document(&key)?;
                let text = self.text_for_summary(summary)?;
                if text != source.source_text() {
                    return None;
                }
                Some(features::CodeActionDocument {
                    source: EditDocument {
                        key: source.key(),
                        uri: summary.uri(),
                        text: source.source_text(),
                        layer: source.layer(),
                        version: source.version(),
                        encoding: self.encoding,
                    },
                    summary,
                })
            })
            .collect()
    }

    pub(super) fn text_for_summary(&self, summary: &FileSummary) -> Option<&str> {
        self.documents
            .document(summary.uri())
            .map(OpenDocument::text)
            .or_else(|| {
                self.query_saved_document(summary.uri())
                    .map(|document| document.text.as_ref())
            })
    }
}
