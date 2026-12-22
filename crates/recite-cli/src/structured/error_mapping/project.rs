//! Preserve declared and resolved schema paths in the command error contract.
use std::path::Path;

use recite_config::ProjectSchemaError;

use super::{ErrorCategory, ErrorCode, ErrorOperation, ErrorParts, generic, input};
use crate::error::{ProjectDefaultError, SchemaSourceRefusal};

#[path = "project/tests.rs"]
#[cfg(test)]
mod tests;

pub(super) fn schema_source(path: &Path, refusal: SchemaSourceRefusal) -> ErrorParts<'_> {
    let code = match refusal {
        SchemaSourceRefusal::Unneeded => ErrorCode::SchemaSourceUnneeded,
        SchemaSourceRefusal::Mismatch => ErrorCode::SchemaSourceMismatch,
    };
    generic(
        ErrorCategory::Input,
        code,
        ErrorOperation::ResolveSchema,
        Some(path),
    )
}

pub(super) fn schema<'a>(
    source: &'a ProjectSchemaError,
    fallback_path: Option<&'a Path>,
) -> ErrorParts<'a> {
    match source {
        ProjectSchemaError::Read { path, .. } => generic(
            ErrorCategory::Io,
            ErrorCode::Read,
            ErrorOperation::Read,
            Some(path),
        ),
        ProjectSchemaError::InvalidPath { path, .. } => generic(
            ErrorCategory::Schema,
            ErrorCode::ProjectSchema,
            ErrorOperation::ResolveSchema,
            Some(path),
        ),
        ProjectSchemaError::OutsideProject { declared, resolved } => (
            ErrorCategory::Schema,
            ErrorCode::ProjectSchema,
            ErrorOperation::ResolveSchema,
            Some(declared),
            Some(resolved),
            None,
        ),
        _ => generic(
            ErrorCategory::Schema,
            ErrorCode::ProjectSchema,
            ErrorOperation::LoadSchema,
            fallback_path,
        ),
    }
}

/// Map what a command could not take from the project to the input it should have been given.
pub(super) fn default<'a>(
    error: &ProjectDefaultError,
    fallback_path: Option<&'a Path>,
) -> ErrorParts<'a> {
    match error {
        ProjectDefaultError::BlockRequired { .. }
        | ProjectDefaultError::FixturesRequired
        | ProjectDefaultError::FixtureAmbiguous { .. }
        | ProjectDefaultError::AssetRequired
        | ProjectDefaultError::SceneAmbiguous { .. }
        | ProjectDefaultError::CoverageSceneRequired
        | ProjectDefaultError::CoverageFixturesRequired
        | ProjectDefaultError::CoverageFixturePattern { .. }
        | ProjectDefaultError::BlockUnused { .. }
        | ProjectDefaultError::BlockAmbiguous { .. }
        | ProjectDefaultError::SceneUnknown { .. }
        | ProjectDefaultError::FixtureSceneUnknown { .. }
        | ProjectDefaultError::RecordOtherScene { .. }
        | ProjectDefaultError::NoScenes
        | ProjectDefaultError::PlaySource { .. }
        | ProjectDefaultError::SceneNeedsProject => input(
            ErrorCode::ProjectDiscovery,
            ErrorOperation::DiscoverProject,
            fallback_path,
        ),
        ProjectDefaultError::BlockUnknown { .. } => input(
            ErrorCode::BlockUnknown,
            ErrorOperation::DiscoverProject,
            fallback_path,
        ),
        ProjectDefaultError::SchemaFreshPair
        | ProjectDefaultError::SchemaFreshNoSchema
        | ProjectDefaultError::SchemaFreshNoProducer
        | ProjectDefaultError::SchemaProducer { .. } => input(
            ErrorCode::ProjectSchema,
            ErrorOperation::DiscoverProject,
            fallback_path,
        ),
        ProjectDefaultError::OutputRequired | ProjectDefaultError::StructuredOutputRequired => {
            input(
                ErrorCode::ProjectDiscovery,
                ErrorOperation::WriteOutput,
                fallback_path,
            )
        }
        ProjectDefaultError::SchemaRequired => input(
            ErrorCode::ProjectSchema,
            ErrorOperation::Validate,
            fallback_path,
        ),
        ProjectDefaultError::NoInputsOutsideProject => input(
            ErrorCode::NoInputs,
            ErrorOperation::CollectInputs,
            fallback_path,
        ),
    }
}
