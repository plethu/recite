use recite_compiler::authoring::SavedDocument;
use recite_core::project::validate_project_manifest_source;
use recite_writer_model::ProjectContext;

use crate::FileError;

pub fn share_saved_source(
    context: &mut ProjectContext,
    key: &recite_core::DocumentKey,
    saved: &std::sync::Arc<str>,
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

pub fn load(report: &recite_config::ProjectDiscoveryReport) -> Result<ProjectContext, FileError> {
    let manifest = report.manifest();
    let schema = if let Some(loaded) = manifest.load_schema()? {
        let loaded = loaded.into_report();
        if !loaded.diagnostics.is_empty() {
            return Err(FileError::Validation(loaded.diagnostics));
        }
        loaded.schema
    } else {
        None
    };
    let diagnostics = validate_project_manifest_source(manifest.source(), schema.as_ref());
    if !diagnostics.is_empty() {
        return Err(FileError::Validation(diagnostics));
    }
    Ok(ProjectContext {
        documents: report
            .files()?
            .documents()
            .iter()
            .map(|document| SavedDocument::new(document.key().clone(), document.text()))
            .collect(),
        schema,
        indent: manifest.source().manifest().format.indent,
    })
}

pub fn diagnostic_messages(diagnostics: &[recite_core::Diagnostic]) -> String {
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
