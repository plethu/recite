use std::sync::Arc;

use recite_compiler::authoring::SavedDocument;
use recite_core::Diagnostic;
use recite_writer_model::ProjectContext;

use crate::FileError;

pub fn share_saved_source(
    context: &mut ProjectContext,
    key: &recite_core::DocumentKey,
    saved: &Arc<str>,
) {
    if let Some(document) = context
        .documents
        .iter_mut()
        .find(|document| document.key() == key)
        && document.text() == saved.as_ref()
    {
        // Discovery and the later regular-file read keep their own authority
        // when disk changed between them. Only equal immutable bytes coalesce.
        *document = SavedDocument::from_shared(key.clone(), saved.clone());
    }
}

/// What a project's documents are checked against, and the warnings about its manifest and schema.
pub struct LoadedContext {
    pub context: ProjectContext,
    pub warnings: Arc<[Diagnostic]>,
}

pub fn load(report: &recite_config::ProjectDiscoveryReport) -> Result<LoadedContext, FileError> {
    let documents = report
        .files()?
        .documents()
        .iter()
        .map(|document| SavedDocument::new(document.key().clone(), document.text()))
        .collect();
    let (schema, warnings) = report
        .check()?
        .into_result()
        .map_err(FileError::Validation)?;
    Ok(LoadedContext {
        context: ProjectContext {
            documents,
            schema,
            indent: report.manifest().source().manifest().format.indent,
        },
        warnings: warnings.into(),
    })
}

pub fn diagnostic_messages(diagnostics: &[Diagnostic]) -> String {
    diagnostics
        .iter()
        .map(|diagnostic| {
            format!(
                "{}:{} · {} · {}",
                diagnostic.span.file,
                diagnostic.span.start.line(),
                diagnostic.code,
                diagnostic.message
            )
        })
        .collect::<Vec<_>>()
        .join("\n")
}

#[cfg(test)]
mod tests;
