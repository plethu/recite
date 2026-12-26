//! Renaming a block in the dialogue, the manifest and the fixtures.

use lsp_types::{
    DocumentChanges, OneOf, OptionalVersionedTextDocumentIdentifier, TextDocumentEdit, TextEdit,
    Uri, WorkspaceEdit,
};
use recite_compiler::authoring::{
    AuthoringEditOperation, AuthoringQuery, BlockFile, BlockFileKind, BlockFileRefusal,
    BlockFileRename,
};
use recite_core::{DocumentKey, SourcePosition};
use recite_ui::MsgId;

use super::{LspWorkspace, RenameRefusal};
use crate::edit_projection::project_plan;
use crate::paths::{file_path_to_uri, uri_to_file_path};
use crate::position::source_range_to_lsp;

struct EditedFile {
    uri: Uri,
    open_version: Option<i32>,
}

impl LspWorkspace {
    pub(super) fn block_rename(
        &self,
        partition: &str,
        key: &DocumentKey,
        position: SourcePosition,
        new_name: &str,
        query: &AuthoringQuery<'_>,
    ) -> Result<Option<WorkspaceEdit>, RenameRefusal> {
        let Ok(plan) = query.plan_rename_block(key, position, new_name) else {
            return Ok(None);
        };
        let Some(mut edit) = project_plan(&plan, query, &self.navigation_documents(partition))
        else {
            return Ok(None);
        };
        let renames = plan
            .rename_in_block_files(query, self.block_files(partition)?)
            .map_err(|refusal| self.block_file_refusal(partition, plan.operation(), refusal))?;
        if let Some(DocumentChanges::Edits(edits)) = &mut edit.document_changes {
            edits.extend(renames.into_iter().map(|rename| self.file_edit(rename)));
        }
        Ok(Some(edit))
    }

    /// The project's manifest and fixtures as they are now, open buffers in place of their files.
    fn block_files(&self, partition: &str) -> Result<Vec<BlockFile<EditedFile>>, RenameRefusal> {
        let Some(manifest) = self.saved.manifest_for_partition(partition) else {
            return Ok(Vec::new());
        };
        let unreadable = || self.refusal(MsgId::LspRenameBlockUnreadable, []);
        let path = manifest.manifest_path();
        let open = self
            .documents
            .documents()
            .find(|document| document.identity().saved_path.as_deref() == Some(path));
        let (file, text) = match open {
            Some(document) => (
                EditedFile {
                    uri: document.identity().uri.clone(),
                    open_version: Some(document.version()),
                },
                document.shared_text(),
            ),
            None => (
                EditedFile {
                    uri: file_path_to_uri(path).ok_or_else(unreadable)?,
                    open_version: None,
                },
                recite_core::read_text(path)
                    .map_err(|_| unreadable())?
                    .into(),
            ),
        };
        let mut files = vec![BlockFile {
            file,
            kind: BlockFileKind::Manifest,
            text,
        }];
        let (fixtures, incomplete) = self.project_fixtures(partition);
        if incomplete {
            return Err(unreadable());
        }
        files.extend(fixtures.into_iter().map(|fixture| BlockFile {
            kind: BlockFileKind::Fixture,
            text: fixture.source.source_index().source().into(),
            file: EditedFile {
                uri: fixture.uri,
                open_version: fixture.open_version,
            },
        }));
        Ok(files)
    }

    fn file_edit(&self, rename: BlockFileRename<EditedFile>) -> TextDocumentEdit {
        let edits = rename
            .changes()
            .filter_map(|(range, text)| {
                Some(OneOf::Left(TextEdit {
                    range: source_range_to_lsp(rename.source_index(), range, self.encoding)?,
                    new_text: text.to_owned(),
                }))
            })
            .collect();
        TextDocumentEdit {
            text_document: OptionalVersionedTextDocumentIdentifier {
                uri: rename.file.uri,
                version: rename.file.open_version,
            },
            edits,
        }
    }

    fn block_file_refusal(
        &self,
        partition: &str,
        operation: &AuthoringEditOperation,
        refusal: BlockFileRefusal<EditedFile>,
    ) -> RenameRefusal {
        let root = self
            .saved
            .manifest_for_partition(partition)
            .map(recite_config::ProjectManifest::project_root);
        let shown = |file: &EditedFile| {
            uri_to_file_path(&file.uri)
                .as_deref()
                .map(|path| {
                    root.and_then(|root| path.strip_prefix(root).ok())
                        .unwrap_or(path)
                })
                .map_or_else(
                    || file.uri.as_str().to_owned(),
                    |path| path.to_string_lossy().replace('\\', "/"),
                )
        };
        let AuthoringEditOperation::RenameBlock { from, to } = operation else {
            unreachable!("only a block rename touches these files");
        };
        match refusal {
            BlockFileRefusal::Shared { files } => self.refusal(
                MsgId::LspRenameBlockShared,
                [
                    ("block", from.to_string()),
                    (
                        "files",
                        files.iter().map(shown).collect::<Vec<_>>().join(", "),
                    ),
                ],
            ),
            BlockFileRefusal::Taken { file } => self.refusal(
                MsgId::LspRenameBlockTaken,
                [("block", to.to_string()), ("file", shown(&file))],
            ),
        }
    }
}
