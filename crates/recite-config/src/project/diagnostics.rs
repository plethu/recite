use std::path::{Path, PathBuf};

use recite_core::diagnostic_contracts::arguments;
use recite_core::{Diagnostic, DiagnosticContract, DiagnosticSeverity, SourcePosition, SourceSpan};

use super::manifest::PROJECT_MANIFEST_FILE;

#[path = "diagnostic_error.rs"]
mod diagnostic_error;
#[path = "diagnostic_render.rs"]
mod diagnostic_render;

/// A typed, deterministic discovery diagnostic. Warnings remain in the report
/// so callers can present overlap policy without reconstructing it from text.
#[derive(Clone, Debug, Eq, PartialEq)]
#[non_exhaustive]
pub enum DiscoveryDiagnostic {
    InvalidSourceRoot { root: String, reason: String },
    InvalidExclude { pattern: String, reason: String },
    RootMissing { path: PathBuf },
    RootRead { path: PathBuf, message: String },
    RootOutsideProject { path: PathBuf },
    DuplicateRoot { path: PathBuf },
    OverlappingRoot { path: PathBuf, owner: PathBuf },
    RootNotDirectory { path: PathBuf },
    ReadDirectory { path: PathBuf, message: String },
    NonUtf8Path { path: PathBuf },
    FileOutsideProject { path: PathBuf, target: PathBuf },
    NonUtf8Source { path: PathBuf },
    InvalidDocumentKey { path: PathBuf, reason: String },
}

/// Failure that prevents a project index from being constructed.
#[derive(Clone, Debug, Eq, PartialEq, thiserror::Error)]
#[non_exhaustive]
pub enum ProjectDiscoveryError {
    #[error("could not find {PROJECT_MANIFEST_FILE} from {start}")]
    NotFound { start: PathBuf },
    #[error("could not read project manifest {path}: {message}")]
    Read { path: PathBuf, message: String },
    #[error("project manifest {path} is not valid UTF-8")]
    NonUtf8 { path: PathBuf },
    #[error("project manifest {path} is malformed: {detail}")]
    Malformed {
        path: PathBuf,
        detail: String,
        diagnostics: Vec<Diagnostic>,
    },
    #[error("project manifest {path} must declare format_version = {expected}")]
    MissingFormatVersion { path: PathBuf, expected: u32 },
    #[error("project manifest {path} uses unsupported format_version {found}; expected {expected}")]
    UnsupportedFormatVersion {
        path: PathBuf,
        found: u32,
        expected: u32,
    },
    #[error("project manifest {path} has invalid source root {root:?}: {reason}")]
    InvalidSourceRoot {
        path: PathBuf,
        root: String,
        reason: String,
    },
    #[error("project manifest {path} has invalid exclude {pattern:?}: {reason}")]
    InvalidExclude {
        path: PathBuf,
        pattern: String,
        reason: String,
    },
    #[error("project manifest {path} has invalid catalogue pattern {pattern:?}: {reason}")]
    InvalidCatalog {
        path: PathBuf,
        pattern: String,
        reason: String,
    },
    #[error("project manifest {path} has invalid fixture pattern {pattern:?}: {reason}")]
    InvalidFixture {
        path: PathBuf,
        pattern: String,
        reason: String,
    },
    #[error("project source roots contain duplicate canonical path {path}")]
    DuplicateRoot { path: PathBuf, manifest: PathBuf },
}

fn structured_diagnostic(
    contract: &DiagnosticContract<arguments::Detail>,
    severity: DiagnosticSeverity,
    message: String,
    path: &Path,
) -> Diagnostic {
    contract.diagnostic(
        severity,
        message.clone(),
        point_span(path),
        arguments::Detail { detail: message },
    )
}

fn point_span(path: &Path) -> SourceSpan {
    SourceSpan::point(path.to_string_lossy().into_owned(), SourcePosition::START)
}

fn display(path: &Path) -> String {
    path.to_string_lossy().replace('\\', "/")
}
