use recite_ui::UiCatalog;
use std::collections::{BTreeMap, BTreeSet};

use super::SnapshotGeneration;
use super::config::schema_paths_for_saved;
use super::project_index::SavedProjectIndex;
use super::schema_index::SchemaIndex;
use super::snapshot::LiveProjectSnapshot;
use super::{DiagnosticRefresh, LspWorkspace, WorkspaceConfig};
use crate::diagnostics::DiagnosticSource;
use crate::documents::OpenDocumentStore;

impl LspWorkspace {
    #[cfg(any(test, feature = "bench-support"))]
    pub(crate) fn with_ui_catalog(
        config: WorkspaceConfig,
        ui_catalog: UiCatalog,
    ) -> Result<Self, recite_compiler::authoring::AuthoringError> {
        Self::with_control(
            config,
            std::sync::Arc::new(ui_catalog),
            recite_compiler::authoring::CancellationToken::new(),
        )
    }

    pub(crate) fn with_control(
        config: WorkspaceConfig,
        ui_catalog: std::sync::Arc<UiCatalog>,
        control: recite_compiler::authoring::CancellationToken,
    ) -> Result<Self, recite_compiler::authoring::AuthoringError> {
        control.checkpoint()?;
        let saved = SavedProjectIndex::discover(&config);
        let schema_override_path = config.schema_override_path;
        let encoding = config.encoding;
        let documents = OpenDocumentStore::default();
        let schema_paths = schema_paths_for_saved(&saved, schema_override_path.as_ref());
        let mut schemas = BTreeMap::new();
        let partition_ids = saved.partition_ids();
        for id in partition_ids {
            let path = schema_paths.get(&id).cloned().flatten();
            schemas.insert(id, SchemaIndex::load(path));
        }
        let generation = SnapshotGeneration(0);
        let mut workspace = LspWorkspace {
            control,
            saved: saved.clone(),
            documents: documents.clone(),
            partitions: BTreeMap::new(),
            snapshot: LiveProjectSnapshot::empty(generation),
            query_index: std::sync::Arc::default(),
            schema_override_path,
            schema_paths,
            retired_schema_uris: BTreeSet::new(),
            retired_schema_targets: BTreeMap::new(),
            generation,
            next_partition_build_id: super::PartitionBuildId::default(),
            ui_catalog,
            encoding,
            prose: std::sync::Arc::default(),
            translation: std::sync::Arc::default(),
            #[cfg(feature = "stdio")]
            save_impact: std::sync::Arc::default(),
        };
        workspace.rebuild_for_documents_with_schemas(saved, documents, &schemas)?;
        Ok(workspace)
    }

    pub(crate) fn diagnostic_related_sources(
        &self,
        uri: &lsp_types::Uri,
        diagnostics: &[recite_core::Diagnostic],
    ) -> Vec<DiagnosticSource<'_>> {
        if diagnostics
            .iter()
            .all(|diagnostic| diagnostic.related_presentations.is_empty())
        {
            return Vec::new();
        }
        self.diagnostic_sources_for_uri(uri)
    }

    pub(crate) fn diagnostic_sources_for_uri(
        &self,
        uri: &lsp_types::Uri,
    ) -> Vec<DiagnosticSource<'_>> {
        if self.query_is_schema(uri) {
            return self.diagnostic_sources_for_partition(None);
        }
        self.diagnostic_sources_for_partition(self.query_partition_for_uri(uri).as_deref())
    }

    fn diagnostic_sources_for_partition(
        &self,
        partition: Option<&str>,
    ) -> Vec<DiagnosticSource<'_>> {
        self.snapshot
            .summaries()
            .iter()
            .filter_map(|summary| {
                if let Some(partition) = partition
                    && self.query_partition_for_uri(summary.uri()).as_deref() != Some(partition)
                {
                    return None;
                }
                let path = super::document_key_for_identity(&summary.identity)?;
                Some(DiagnosticSource {
                    path: path.as_str().to_owned(),
                    uri: summary.uri(),
                    text: self.text_for_summary(summary)?,
                })
            })
            .collect()
    }

    pub(crate) fn project_diagnostics_all(&self) -> Vec<DiagnosticRefresh> {
        #[cfg(feature = "stdio")]
        let with_impact = self
            .save_impact
            .values()
            .filter_map(|impact| Some(&impact.manifest.as_ref()?.path))
            .collect::<BTreeSet<_>>();
        #[cfg(not(feature = "stdio"))]
        let with_impact = BTreeSet::<&std::path::PathBuf>::new();
        let discovered = self
            .saved
            .manifest_diagnostics()
            .values()
            .filter(|entry| !with_impact.contains(&entry.path))
            .filter_map(|entry| {
                Some(DiagnosticRefresh::Publish(super::DocumentDiagnostics {
                    uri: crate::paths::file_path_to_uri(&entry.path)?,
                    text: entry.text.clone().into(),
                    version: None,
                    diagnostics: entry.diagnostics.clone(),
                    generation: self.generation,
                }))
            });
        #[cfg(feature = "stdio")]
        let discovered = discovered.chain(self.save_impact_manifests());
        discovered.collect()
    }
}
