//! `recite import`: brings dialogue from another tool into a new Recite project, previewing what
//! carries over until `--output` names where to write it.
use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};

use clap::{Args, ValueEnum};
use recite_core::schema::ProjectSchema;
use recite_import::{FieldMapping, ImportReport, ImportRequest, ImportStatus, SourceFamily};

use crate::args::OutputFormat;
use crate::error::CliError;
use crate::fs::load_optional_schema;
use crate::i18n::Messages;

mod inputs;
mod project;
mod summary;

pub(crate) use inputs::Inputs;

#[derive(Clone, Copy, Debug, ValueEnum)]
pub(crate) enum Family {
    Json,
    Csv,
    Twee,
    Ink,
    Yarn,
}

impl From<Family> for SourceFamily {
    fn from(value: Family) -> Self {
        match value {
            Family::Json => Self::Json,
            Family::Csv => Self::Csv,
            Family::Twee => Self::Twee,
            Family::Ink => Self::Ink,
            Family::Yarn => Self::Yarn,
        }
    }
}

#[derive(Debug, Args)]
pub(crate) struct ImportArgs {
    #[arg(required = true)]
    pub(crate) inputs: Vec<PathBuf>,
    #[arg(long, value_enum)]
    pub(crate) from: Family,
    #[arg(long)]
    pub(crate) mapping: Option<PathBuf>,
    #[arg(long)]
    pub(crate) schema: Option<PathBuf>,
    #[arg(long)]
    pub(crate) output: Option<PathBuf>,
    #[arg(long, requires = "output")]
    pub(crate) accept_partial: bool,
    /// Print readable text, or one JSON record per line for editors and CI.
    #[arg(long, value_enum, default_value_t = OutputFormat::Human)]
    pub(crate) format: OutputFormat,
    /// Identifier to copy into each structured record.
    #[arg(long)]
    pub(crate) invocation_id: Option<String>,
}

pub(crate) struct Imported {
    pub(crate) report: ImportReport,
    pub(crate) inputs: Inputs,
    pub(crate) outcome: Outcome,
}

pub(crate) enum Outcome {
    /// The import has errors, so it can't be written.
    Invalid,
    /// No `--output`, so nothing was written.
    Previewed,
    /// Some items were skipped or changed, and `--accept-partial` wasn't given.
    AwaitingAcceptance,
    /// The project was written to this folder.
    Written(PathBuf),
}

impl Outcome {
    pub(crate) const fn succeeded(&self) -> bool {
        matches!(self, Self::Previewed | Self::Written(_))
    }
}

pub(crate) fn run(
    args: &ImportArgs,
    stderr: &mut dyn Write,
    messages: &Messages,
) -> Result<(), CliError> {
    let schema = load_optional_schema(args.schema.as_deref(), stderr, messages)?;
    let imported = import(args, schema.as_ref())?;
    summary::write(stderr, messages, args, &imported)?;
    if imported.outcome.succeeded() {
        Ok(())
    } else {
        Err(CliError::Diagnostics)
    }
}

/// Imports the inputs and, with `--output`, writes the project. `schema` is the schema loaded
/// from `--schema`, which the caller reports on if it is invalid.
pub(crate) fn import(
    args: &ImportArgs,
    schema: Option<&ProjectSchema>,
) -> Result<Imported, CliError> {
    let inputs = Inputs::read(&args.inputs)?;
    let mapping = args.mapping.as_deref().map(read_mapping).transpose()?;
    let files = inputs.files();
    let mut request = ImportRequest::new(args.from.into(), &files);
    request.mapping = mapping.as_ref();
    request.schema = schema;
    let report = recite_import::import(&request).map_err(CliError::Import)?;
    let outcome = match (&report.default_block, report.status, &args.output) {
        (None, _, _) | (_, ImportStatus::Invalid, _) => Outcome::Invalid,
        (Some(_), _, None) => Outcome::Previewed,
        (Some(_), ImportStatus::Partial, Some(_)) if !args.accept_partial => {
            Outcome::AwaitingAcceptance
        }
        (Some(block), _, Some(root)) => {
            let schema = args.schema.as_deref().zip(schema);
            project::write(root, &report, block, schema)?;
            Outcome::Written(root.clone())
        }
    };
    Ok(Imported {
        report,
        inputs,
        outcome,
    })
}

fn read_mapping(path: &Path) -> Result<FieldMapping, CliError> {
    let text = fs::read_to_string(path).map_err(|source| CliError::Read {
        path: path.to_owned(),
        source,
    })?;
    serde_json::from_str(&text).map_err(CliError::ImportJson)
}
