use std::path::{Component, Path, PathBuf};

use recite_core::{
    Diagnostic, DocumentKey,
    diagnostic_contracts::{arguments, config as config_contracts},
    schema::{SchemaLoadReport, load_schema_manifest_str},
};

use super::manifest::ProjectManifest;
use super::project_relative_key;

/// A schema filesystem failure, distinct from schema validation diagnostics.
#[derive(Debug, thiserror::Error)]
#[non_exhaustive]
pub enum ProjectSchemaError {
    #[error("the project's schema must be inside the project folder: {path} ({reason})")]
    InvalidPath { path: PathBuf, reason: String },
    #[error(
        "the project's schema must be inside the project folder: {declared} links to {resolved}"
    )]
    OutsideProject {
        declared: PathBuf,
        resolved: PathBuf,
    },
    #[error("could not read project schema {path}: {source}")]
    Read {
        path: PathBuf,
        #[source]
        source: std::io::Error,
    },
}

impl ProjectSchemaError {
    /// What an editor shows in `manifest` when the path it gives is refused. A schema that can't be
    /// read isn't the manifest's problem.
    #[must_use]
    pub fn manifest_diagnostic(&self, manifest: &ProjectManifest) -> Option<Diagnostic> {
        let detail = match self {
            Self::InvalidPath { path, reason } => format!("{} ({reason})", path.display()),
            Self::OutsideProject { declared, resolved } => {
                format!("{} links to {}", declared.display(), resolved.display())
            }
            Self::Read { .. } => return None,
        };
        let span = manifest.source().key_span(&["project", "schema"]);
        Some(config_contracts::SCHEMA_OUTSIDE_PROJECT.error(
            self.to_string(),
            span,
            arguments::Detail { detail },
        ))
    }
}

/// The declared input identity and strict load report, including diagnostics.
pub struct LoadedProjectSchema {
    key: DocumentKey,
    path: PathBuf,
    report: SchemaLoadReport,
    text: String,
}

impl LoadedProjectSchema {
    pub fn key(&self) -> &DocumentKey {
        &self.key
    }
    pub fn path(&self) -> &std::path::Path {
        &self.path
    }
    pub(super) fn into_parts(self) -> (SchemaLoadReport, String) {
        (self.report, self.text)
    }
    pub fn into_report(self) -> SchemaLoadReport {
        self.report
    }
}

impl ProjectManifest {
    /// Resolve the declared schema identity without reading it. Internal
    /// symlink aliases retain their declared key, even when loading fails.
    pub fn schema_key(&self) -> Result<Option<DocumentKey>, ProjectSchemaError> {
        let Some(declared) = self.source().manifest().project.schema.as_deref() else {
            return Ok(None);
        };
        let path = self.project_root().join(declared);
        let invalid = |reason: &str| ProjectSchemaError::InvalidPath {
            path: path.clone(),
            reason: reason.to_owned(),
        };
        // Joining a verbatim Windows root normalizes dot components. Validate
        // the declaration first so traversal is rejected on every platform.
        if Path::new(declared)
            .components()
            .any(|component| matches!(component, Component::ParentDir))
        {
            return Err(invalid("the path contains .."));
        }
        let relative = path
            .strip_prefix(self.project_root())
            .map_err(|_| invalid("the path is outside the project"))?;
        for component in relative.components() {
            match component {
                Component::Normal(_) | Component::CurDir => {}
                Component::ParentDir => return Err(invalid("the path contains ..")),
                Component::RootDir | Component::Prefix(_) => {
                    return Err(invalid("the path is absolute"));
                }
            }
        }
        let key = project_relative_key(self.project_root(), &path)
            .ok_or_else(|| invalid("the path is not UTF-8"))?;
        DocumentKey::new(key)
            .map(Some)
            .map_err(|error| invalid(&error.to_string()))
    }

    /// Where the declared schema is. Every command and editor that reads it asks here, so they all
    /// refuse the same paths. The file may not exist.
    pub fn schema_path(&self) -> Result<Option<PathBuf>, ProjectSchemaError> {
        let Some(key) = self.schema_key()? else {
            return Ok(None);
        };
        let declared = self.project_root().join(key.as_str());
        match std::fs::canonicalize(&declared) {
            Ok(resolved) if !resolved.starts_with(self.project_root()) => {
                Err(ProjectSchemaError::OutsideProject { declared, resolved })
            }
            _ => Ok(Some(declared)),
        }
    }

    /// Load the schema declared by this source-backed manifest. Canonical
    /// targets must remain inside the project; internal symlinks are accepted.
    /// Diagnostics use the declared path, while filesystem failures identify
    /// the path that failed. No schema is distinct from an invalid schema.
    pub fn load_schema(&self) -> Result<Option<LoadedProjectSchema>, ProjectSchemaError> {
        let (Some(key), Some(declared)) = (self.schema_key()?, self.schema_path()?) else {
            return Ok(None);
        };
        let path = std::fs::canonicalize(&declared).map_err(|source| ProjectSchemaError::Read {
            path: declared.clone(),
            source,
        })?;
        let text = recite_core::read_text(&path).map_err(|source| ProjectSchemaError::Read {
            path: path.clone(),
            source,
        })?;
        let report = load_schema_manifest_str(declared.to_string_lossy().replace('\\', "/"), &text);
        Ok(Some(LoadedProjectSchema {
            key,
            path,
            report,
            text,
        }))
    }
}
