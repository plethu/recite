use std::sync::Arc;

use recite_compiler::authoring::{
    AuthoringError, AuthoringKernel, AuthoringRequest, SavedDocument, SnapshotGeneration,
};
use recite_config::{DeclaredSchema, Incomplete, ProjectDiscoveryReport};

/// Checks a project's dialogue against its schema. The kernel's snapshot has the diagnostics. When
/// some files couldn't be read or the schema is invalid, it leaves out what they might explain.
///
/// # Errors
/// When the kernel refuses the schema or the sources.
pub fn check_sources(
    discovery: &ProjectDiscoveryReport,
    schema: &DeclaredSchema,
) -> Result<AuthoringKernel, AuthoringError> {
    let files = discovery.files();
    let complete = files.is_ok();
    let saved = files
        .unwrap_or_else(Incomplete::into_readable)
        .documents()
        .iter()
        .map(|document| {
            SavedDocument::from_shared(document.key().clone(), Arc::from(document.text()))
        });
    let mut kernel = match schema {
        DeclaredSchema::Absent => AuthoringKernel::new(),
        DeclaredSchema::Invalid => AuthoringKernel::with_unavailable_schema(),
        DeclaredSchema::Loaded(schema) => AuthoringKernel::with_schema(schema.as_ref().clone())?,
    };
    let request = AuthoringRequest::new(SnapshotGeneration::initial(), saved, std::iter::empty());
    if complete {
        kernel.apply(request)?;
    } else {
        kernel.apply_with_incomplete_project(request)?;
    }
    Ok(kernel)
}
