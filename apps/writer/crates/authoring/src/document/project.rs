//! A document's saved project inputs, and the speaker names its schema gives, held together so
//! the names change only with the schema.
use crate::{Document, SpeakerNames};
use recite_compiler::authoring::SavedDocument;
use recite_core::Indent;
use recite_core::markup::DeclaredTags;
use recite_core::schema::ProjectSchema;

/// Immutable saved inputs used beneath the current document's unsaved overlay.
#[derive(Clone, Default)]
pub struct ProjectContext {
    pub documents: Vec<SavedDocument>,
    pub schema: Option<ProjectSchema>,
    /// The manifest's `[format] indent`, which new statements without a neighbour to copy use.
    pub indent: Indent,
}

pub(crate) struct Project {
    documents: Vec<SavedDocument>,
    schema: Option<ProjectSchema>,
    speakers: SpeakerNames,
    indent: Indent,
}
impl From<ProjectContext> for Project {
    fn from(
        ProjectContext {
            documents,
            schema,
            indent,
        }: ProjectContext,
    ) -> Self {
        Self {
            speakers: SpeakerNames::new(schema.as_ref()),
            documents,
            schema,
            indent,
        }
    }
}
impl Project {
    pub(crate) fn documents(&self) -> &[SavedDocument] {
        &self.documents
    }
    pub(crate) fn schema(&self) -> Option<&ProjectSchema> {
        self.schema.as_ref()
    }
    pub(crate) fn speakers(&self) -> &SpeakerNames {
        &self.speakers
    }
    pub(crate) const fn indent(&self) -> Indent {
        self.indent
    }
    pub(crate) fn context(&self) -> ProjectContext {
        ProjectContext {
            documents: self.documents.clone(),
            schema: self.schema.clone(),
            indent: self.indent,
        }
    }
}

impl Document {
    /// The schema's markup tags that catalogues can't recognise without it.
    pub fn declared_tags(&self) -> DeclaredTags {
        self.schema().map(DeclaredTags::from).unwrap_or_default()
    }
}
