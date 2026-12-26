//! Reviewable project rename patches come exclusively from the compiler planner.
use crate::{Document, EditError};
use recite_compiler::authoring::{BlockFile, BlockFileRefusal, CancellationToken};
use recite_core::{DocumentKey, SourcePosition};
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RenameChange {
    pub document: DocumentKey,
    pub before: String,
    pub after: String,
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ProjectRename {
    pub changes: Vec<RenameChange>,
    /// The manifest and fixtures that name the block.
    pub files: Vec<RenameChange>,
}
impl Document {
    /// `files` are the project's manifest and fixtures as they are now.
    pub fn plan_project_rename(
        &self,
        block: &str,
        name: &str,
        files: impl IntoIterator<Item = BlockFile<DocumentKey>>,
    ) -> Result<ProjectRename, EditError> {
        let snapshot = self.kernel().snapshot();
        let declaration = snapshot
            .document(self.key())
            .ok_or(EditError::Position)?
            .summary()
            .blocks()
            .iter()
            .find(|b| b.id().as_str() == block)
            .ok_or(EditError::Destination)?;
        let plan = snapshot.plan_rename_block(
            self.key(),
            SourcePosition::new(declaration.span().start.line(), 4)?,
            name,
        )?;
        let changes = plan
            .apply(snapshot)?
            .into_iter()
            .map(|(document, after)| {
                let before = snapshot
                    .document(&document)
                    .ok_or(EditError::Position)?
                    .source_text()
                    .to_owned();
                Ok(RenameChange {
                    document,
                    before,
                    after,
                })
            })
            .collect::<Result<_, EditError>>()?;
        let files = plan
            .rename_in_block_files(&snapshot.query(&CancellationToken::new()), files)
            .map_err(|refusal| match refusal {
                BlockFileRefusal::Shared { files } => EditError::SharedBlock {
                    block: block.to_owned(),
                    files: files
                        .iter()
                        .map(DocumentKey::as_str)
                        .collect::<Vec<_>>()
                        .join(", "),
                },
                BlockFileRefusal::Taken { file } => EditError::TakenChoice {
                    block: name.to_owned(),
                    file,
                },
            })?
            .into_iter()
            .map(|rename| RenameChange {
                before: rename.source_index().source().to_owned(),
                after: rename.renamed(),
                document: rename.file,
            })
            .collect();
        Ok(ProjectRename { changes, files })
    }
}
