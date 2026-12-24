pub(crate) mod incremental;
pub(crate) mod project;

mod arguments;
mod conditions;
mod effects;
mod ids;
mod localisable_ids;
mod lookalike;
mod markup;
mod metadata;
mod metadata_domains;
mod participation;
mod spans;
pub(crate) mod state;
mod statements;
mod suggest;
mod values;

use std::borrow::Borrow;

use recite_core::{Diagnostic, ast::SourceFile, has_errors, schema::ProjectSchema};

pub(crate) use self::lookalike::Lookalikes;
pub use self::participation::{ValidationCompleteness, ValidationInput, ValidationParticipation};
use self::project::sort_diagnostics_by_source;
use self::state::Validator;
pub(crate) use self::suggest::{NameSuggestion, Names};

/// Result of semantic validation over one or more Recite source files.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ValidationReport {
    pub diagnostics: Vec<Diagnostic>,
}

impl ValidationReport {
    /// Whether the sources can be compiled. They may still have warnings.
    #[must_use]
    pub fn is_ok(&self) -> bool {
        !has_errors(&self.diagnostics)
    }
}

/// Whether all project documents were available for cross-document checks.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ProjectCompleteness {
    Complete,
    Incomplete,
}

/// Validate parsed source files as one project.
#[must_use]
pub fn validate_source_files(source_files: &[SourceFile]) -> ValidationReport {
    validate_inputs(
        source_files.iter().map(ValidationInput::all_complete),
        None,
        ProjectCompleteness::Complete,
    )
}

/// Validate source files with per-document participation and optional schema.
///
/// The caller supplies explicit completeness for each recoverable summary
/// class. Incomplete classes do not contribute speculative diagnostics or
/// project-wide index evidence. `ProjectCompleteness::Incomplete` also defers
/// checks that need the full set of project documents.
#[must_use]
pub fn validate_inputs<'a, I>(
    source_files: I,
    schema: Option<&'a ProjectSchema>,
    project: ProjectCompleteness,
) -> ValidationReport
where
    I: IntoIterator,
    I::Item: std::borrow::Borrow<ValidationInput<'a>>,
{
    if let Some(schema) = schema
        && let Err(diagnostics) = recite_core::schema::validate_project_schema(schema)
    {
        return ValidationReport { diagnostics };
    }
    let mut validator = Validator::new(
        source_files.into_iter().map(|input| *input.borrow()),
        schema,
        project == ProjectCompleteness::Complete,
    );
    validator.validate();
    sort_diagnostics_by_source(&mut validator.diagnostics);

    ValidationReport {
        diagnostics: validator.diagnostics,
    }
}
