//! Bounded migration to ordinary Recite source, with inspectable provenance.
//!
//! This crate performs no filesystem writes and executes no source-language
//! scripts. Callers own inspection, author review and publication of results.

mod articy;
mod builder;
mod catalogs;
mod diagnostics;
mod dialogue;
mod export;
mod guidance;
mod ids;
pub use guidance::{MigrationFinding, MigrationFindingKind, MigrationRemedy};
mod infer;
mod ink;
mod model;
mod names;
mod originals;
mod plurals;
mod records;
mod script;
mod speakers;
mod twee;
mod validate;
mod yarn;

pub use articy::articy_dependencies;
pub use dialogue::read::is_exported_project;
pub use export::{
    CallKind, DEFAULT_LANGUAGE, ExportCatalog, ExportError, ExportFamily, ExportIssue, ExportItem,
    ExportOrigin, ExportReport, ExportRequest, ExportSource, ExportedCall, ExportedFile,
    ExportedValue, export,
};
pub use model::{
    Action, FieldMapping, ImportItem, ImportReport, ImportStatus, ImportedCatalog, ImportedProject,
    ImportedScene, ImportedSource, ImportedVariable, Location, Provenance, SourceFamily,
    SourceMapping, UnconvertedText, VariableAccess, VariableFunction, VariableValue,
};

pub use originals::{OriginalNames, OriginalNamesError};

use builder::Builder;
use ids::ImportedIds;
use ink::INK;
pub use ink::ink_includes;
use names::{BlockNames, FileIndex};
use recite_core::Indent;
use recite_core::schema::ProjectSchema;
use script::unconverted::unconverted_text as unconverted_text_of;
use twee::TWEE;
use yarn::YARN;

/// One input document.
#[derive(Clone, Copy, Debug)]
#[non_exhaustive]
pub struct ImportFile<'a> {
    /// Stable source identity used in provenance and generated IDs, such as the document's path
    /// relative to the folder the inputs share.
    pub source_id: &'a str,
    /// The project-relative path its Recite source is written to, which other files' jumps name.
    pub recite_path: &'a str,
    pub source: &'a str,
}

impl<'a> ImportFile<'a> {
    #[must_use]
    pub fn new(source_id: &'a str, recite_path: &'a str, source: &'a str) -> Self {
        Self {
            source_id,
            recite_path,
            source,
        }
    }
}

/// A language's translations in a format of the tool's own, such as Yarn Spinner's string tables.
#[derive(Clone, Copy, Debug)]
#[non_exhaustive]
pub struct TranslationTable<'a> {
    /// A BCP 47 tag.
    pub language: &'a str,
    /// What an [`ImportFile`] has.
    pub source_id: &'a str,
    pub source: &'a str,
}

impl<'a> TranslationTable<'a> {
    #[must_use]
    pub fn new(language: &'a str, source_id: &'a str, source: &'a str) -> Self {
        Self {
            language,
            source_id,
            source,
        }
    }
}

/// Inputs shared by library and CLI callers.
#[non_exhaustive]
pub struct ImportRequest<'a> {
    pub family: SourceFamily,
    /// Imported and validated together as one project. The first block of the first file is the
    /// default block. For articy, pass the manifest first and the documents returned by
    /// [`articy_dependencies`] after it, with each dependency's filename as its source ID.
    pub files: &'a [ImportFile<'a>],
    pub mapping: Option<&'a FieldMapping>,
    pub schema: Option<&'a ProjectSchema>,
    /// Whether the caller writes code that looks after the script's variables. Without it, what
    /// the game has to do for them is reported.
    pub writes_game_code: bool,
    /// The BCP 47 tag of the language the files are written in, when the tool's project says.
    pub language: Option<&'a str>,
    /// Only Yarn Spinner has these.
    pub translations: &'a [TranslationTable<'a>],
    /// What each level of nesting is written as in the generated sources.
    pub indent: Indent,
}

impl<'a> ImportRequest<'a> {
    /// The target that can reproduce this input format, or why it is import-only.
    pub fn export_target(&self) -> Result<ExportFamily, &'static str> {
        match self.family {
            SourceFamily::Ink => Ok(ExportFamily::Ink),
            SourceFamily::Yarn => Ok(ExportFamily::Yarn),
            SourceFamily::Twee => Ok(ExportFamily::Twee),
            SourceFamily::Articy => Err("Recite cannot reconstruct articy packages and templates."),
            SourceFamily::Json
                if self
                    .files
                    .iter()
                    .any(|file| is_exported_project(file.source)) =>
            {
                Ok(ExportFamily::Json)
            }
            SourceFamily::Json | SourceFamily::Csv => {
                Err("Flat records cannot carry a whole dialogue project.")
            }
        }
    }

    /// A request with no mapping or schema, written with the default indentation.
    #[must_use]
    pub fn new(family: SourceFamily, files: &'a [ImportFile<'a>]) -> Self {
        Self {
            family,
            files,
            mapping: None,
            schema: None,
            writes_game_code: false,
            language: None,
            translations: &[],
            indent: Indent::default(),
        }
    }
}

/// Internal/native contract failures, distinct from reported bad input.
#[derive(Debug, thiserror::Error)]
#[non_exhaustive]
pub enum ImportError {
    #[error(transparent)]
    Core(#[from] recite_core::CoreValueError),
    #[error(transparent)]
    Presentation(#[from] recite_core::DiagnosticPresentationError),
    #[error(transparent)]
    Record(#[from] recite_core::DiagnosticRecordError),
    #[error("source position exceeds the supported range")]
    PositionOverflow,
    #[error(transparent)]
    Compile(#[from] recite_compiler::compile::CompileError),
    #[error(transparent)]
    Export(#[from] ExportError),
    #[error(transparent)]
    Json(#[from] serde_json::Error),
    #[error(transparent)]
    CompiledValue(#[from] recite_core::compiled::CompiledValueError),
}

/// Inspect bounded inputs and validate their generated sources together using the native parser
/// and compiler validators. Invalid input is represented in the report.
pub fn import(request: &ImportRequest<'_>) -> Result<ImportReport, ImportError> {
    if request.family == SourceFamily::Json
        && let Some(file) = request
            .files
            .iter()
            .find(|file| file.source.trim_start().starts_with('{'))
    {
        return dialogue::read::read(request, file);
    }
    match request.family {
        SourceFamily::Articy => return articy::read(request),
        SourceFamily::Yarn => return yarn::read(request),
        SourceFamily::Ink => return script::read(request, &INK),
        SourceFamily::Twee => return script::read(request, &TWEE),
        SourceFamily::Json | SourceFamily::Csv => {}
    }
    // Jumps can name blocks defined later or in another file, so every file is read once to
    // learn its block names before any source is generated.
    let unresolved = BlockNames::unresolved();
    let defined = request
        .files
        .iter()
        .enumerate()
        .map(|(index, file)| {
            let mut ids = ImportedIds::default();
            let mut builder = Builder::new(
                FileIndex::new(index),
                file,
                request.indent,
                &unresolved,
                &mut ids,
            );
            records::read(request, file.source, &mut builder)?;
            Ok(builder.finish()?.defined_blocks())
        })
        .collect::<Result<Vec<_>, ImportError>>()?;
    let names = BlockNames::new(request.files, &defined);
    let mut ids = ImportedIds::default();
    let mut generated = Vec::with_capacity(request.files.len());
    for (index, file) in request.files.iter().enumerate() {
        let mut builder = Builder::new(
            FileIndex::new(index),
            file,
            request.indent,
            &names,
            &mut ids,
        );
        records::read(request, file.source, &mut builder)?;
        generated.push(builder.finish()?);
    }
    validate::report(request.family, request.schema, generated)
}

/// The field names a JSON or CSV source offers to a [`FieldMapping`], in the order they first
/// appear, or `None` when it isn't a list of records with named fields or the family has none.
#[must_use]
pub fn record_fields(family: SourceFamily, source: &str) -> Option<Vec<String>> {
    match family {
        SourceFamily::Json | SourceFamily::Csv => records::field_names_in(family, source),
        SourceFamily::Twee | SourceFamily::Ink | SourceFamily::Yarn | SourceFamily::Articy => None,
    }
}

/// What's said in the passages that `report`, which came from importing `files` with `schema`,
/// leaves to convert.
///
/// # Errors
///
/// When a file has more lines than a position can count.
pub fn unconverted_text(
    report: &ImportReport,
    files: &[ImportFile<'_>],
    schema: Option<&ProjectSchema>,
) -> Result<Vec<UnconvertedText>, ImportError> {
    match report.family {
        SourceFamily::Yarn => unconverted_text_of(&YARN, report, files, schema),
        SourceFamily::Ink => unconverted_text_of(&INK, report, files, schema),
        SourceFamily::Twee => unconverted_text_of(&TWEE, report, files, schema),
        SourceFamily::Json | SourceFamily::Csv | SourceFamily::Articy => Ok(Vec::new()),
    }
}
