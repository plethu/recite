use std::path::{Path, PathBuf};

use recite_core::{
    Diagnostic, DocumentKey, has_errors, project::validate_project_manifest_source,
    schema::ProjectSchema,
};

use super::{DiscoveryDiagnostic, ProjectDiscoveryReport, ProjectManifest, ProjectSchemaError};

/// The schema a project's manifest names.
#[derive(Clone, Debug)]
pub enum DeclaredSchema {
    /// The manifest names none.
    Absent,
    /// It has errors, so nothing can be said about the names dialogue takes from it.
    Invalid,
    Loaded(Box<ProjectSchema>),
}

impl DeclaredSchema {
    #[must_use]
    pub fn loaded(&self) -> Option<&ProjectSchema> {
        match self {
            Self::Loaded(schema) => Some(schema),
            Self::Absent | Self::Invalid => None,
        }
    }
}

/// A project's schema and everything found while reading its files, manifest and schema. The
/// caller decides which findings to show and which to refuse.
#[derive(Clone, Debug)]
pub struct ProjectCheck {
    schema: DeclaredSchema,
    schema_file: Option<(DocumentKey, PathBuf)>,
    diagnostics: Vec<Diagnostic>,
    schema_text: Option<String>,
}

impl ProjectCheck {
    #[must_use]
    pub fn schema(&self) -> &DeclaredSchema {
        &self.schema
    }

    /// The schema's project-relative path, as the manifest gives it.
    #[must_use]
    pub fn schema_key(&self) -> Option<&DocumentKey> {
        self.schema_file.as_ref().map(|(key, _)| key)
    }

    /// The file the schema was read from, with links followed.
    #[must_use]
    pub fn schema_path(&self) -> Option<&Path> {
        self.schema_file.as_ref().map(|(_, path)| path.as_path())
    }

    #[must_use]
    pub fn schema_text(&self) -> Option<&str> {
        self.schema_text.as_deref()
    }

    #[must_use]
    pub fn diagnostics(&self) -> &[Diagnostic] {
        &self.diagnostics
    }

    #[must_use]
    pub fn into_parts(self) -> (DeclaredSchema, Vec<Diagnostic>) {
        (self.schema, self.diagnostics)
    }

    /// The schema, if the manifest names one, and the warnings.
    ///
    /// # Errors
    /// Every diagnostic, when at least one is an error.
    pub fn into_result(self) -> Result<(Option<ProjectSchema>, Vec<Diagnostic>), Vec<Diagnostic>> {
        if has_errors(&self.diagnostics) {
            return Err(self.diagnostics);
        }
        match self.schema {
            DeclaredSchema::Invalid => Err(self.diagnostics),
            DeclaredSchema::Absent => Ok((None, self.diagnostics)),
            DeclaredSchema::Loaded(schema) => Ok((Some(*schema), self.diagnostics)),
        }
    }
}

impl ProjectDiscoveryReport {
    /// Loads the schema and checks the manifest against it. The diagnostics also cover the files
    /// discovery couldn't read. Dialogue itself isn't checked.
    ///
    /// # Errors
    /// When the schema is refused or can't be read.
    pub fn check(&self) -> Result<ProjectCheck, ProjectSchemaError> {
        let manifest = self.manifest();
        let mut diagnostics: Vec<_> = self
            .diagnostics()
            .iter()
            .map(DiscoveryDiagnostic::as_core_diagnostic)
            .collect();
        let (schema, schema_file, schema_text) = match manifest.load_schema()? {
            None => (DeclaredSchema::Absent, None, None),
            Some(loaded) => {
                let file = (loaded.key().clone(), loaded.path().to_owned());
                let (report, text) = loaded.into_parts();
                diagnostics.extend(report.diagnostics);
                let schema = report.schema.map_or(DeclaredSchema::Invalid, |schema| {
                    DeclaredSchema::Loaded(Box::new(schema))
                });
                (schema, Some(file), Some(text))
            }
        };
        diagnostics.extend(validate_project_manifest_source(
            manifest.source(),
            schema.loaded(),
        ));
        Ok(ProjectCheck {
            schema,
            schema_file,
            schema_text,
            diagnostics,
        })
    }
}

impl ProjectManifest {
    /// The declared schema when it loads, for tools that only do less without it. Anything that
    /// reports problems uses [`ProjectDiscoveryReport::check`].
    #[must_use]
    pub fn schema_if_valid(&self) -> Option<ProjectSchema> {
        self.load_schema().ok()??.into_report().schema
    }
}
