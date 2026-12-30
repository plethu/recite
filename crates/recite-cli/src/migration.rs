//! `recite import`: brings dialogue from another tool into a new Recite project, previewing what
//! carries over until `--output` names where to write it.
use std::io::{self, IsTerminal, Write};
use std::path::{Path, PathBuf};

use clap::Args;
use recite_core::schema::ProjectSchema;
use recite_import::{FieldMapping, ImportReport, ImportRequest, ImportStatus};
use recite_protocol::conversion::Readiness;

use crate::args::OutputFormat;
use crate::diagnostics::report_diagnostics;
use crate::error::{CliError, ImportInputError};
use crate::i18n::Messages;

mod check;
mod discover;
mod family;
mod game;
mod guide;
mod inputs;
mod instructions;
mod project;
mod prompt;
pub(crate) mod schema;
mod story;
mod summary;
mod yarn_project;

pub(crate) use family::Family;
pub(crate) use game::Game;
use game::GameOutcome;
pub(crate) use inputs::Inputs;
use project::PreparedProject;
pub(crate) use prompt::Prompt;
use schema::CapturedSchema;
use story::Story;

#[derive(Debug, Args)]
pub(crate) struct ImportArgs {
    pub(crate) inputs: Vec<PathBuf>,
    #[arg(long, value_enum)]
    pub(crate) from: Option<Family>,
    #[arg(long)]
    pub(crate) mapping: Option<PathBuf>,
    #[arg(long)]
    pub(crate) schema: Option<PathBuf>,
    #[arg(long, value_enum)]
    pub(crate) game: Option<Game>,
    #[arg(long)]
    pub(crate) output: Option<PathBuf>,
    #[arg(long, requires = "output", value_name = "PROJECT")]
    pub(crate) guide_root: Option<PathBuf>,
    #[arg(long, value_name = "PROJECT", requires = "inputs",
        conflicts_with_all = ["output", "mapping", "game", "accept_partial", "format"])]
    pub(crate) check: Option<PathBuf>,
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
    Previewed(Readiness),
    /// Some items were skipped or changed, and `--accept-partial` wasn't given.
    AwaitingAcceptance(Readiness),
    Written(Written),
}

pub(crate) struct Written {
    /// The project's folder.
    pub(crate) root: PathBuf,
    pub(crate) game: GameOutcome,
    readiness: Readiness,
    pub(crate) unconverted_passages: usize,
}

impl Outcome {
    pub(crate) const fn readiness(&self) -> Option<Readiness> {
        match self {
            Self::Invalid => None,
            Self::Previewed(readiness) | Self::AwaitingAcceptance(readiness) => Some(*readiness),
            Self::Written(written) => Some(written.readiness),
        }
    }

    pub(crate) const fn succeeded(&self) -> bool {
        matches!(self, Self::Previewed(_) | Self::Written(_))
    }
}

pub(crate) fn run(
    args: &ImportArgs,
    stderr: &mut dyn Write,
    messages: &Messages,
) -> Result<(), CliError> {
    let interactive = args.format == OutputFormat::Human
        && io::stdin().is_terminal()
        && io::stderr().is_terminal();
    if args.inputs.is_empty() {
        if !interactive {
            return Err(ImportInputError::NoInputs.into());
        }
        let mut stdin = io::stdin().lock();
        return guide::run(
            &mut Prompt::new(&mut stdin, stderr, messages),
            Path::new("."),
        );
    }
    let schema = load_schema(args.schema.as_deref(), stderr, messages)?;
    if let Some(project) = &args.check {
        return check::run(
            args,
            project,
            schema.as_ref().map(|schema| &schema.model),
            stderr,
            messages,
        );
    }
    let mut reviewed = false;
    let imported = import_with_consent(args, schema.as_ref(), |report, inputs, readiness| {
        if !interactive {
            return Ok(false);
        }
        summary::review(stderr, messages, report, inputs, None)?;
        summary::preview_readiness(stderr, messages, readiness)?;
        reviewed = true;
        let mut stdin = io::stdin().lock();
        Ok(summary::confirm_partial(
            &mut Prompt::new(&mut stdin, stderr, messages),
            report,
            readiness,
        )? == Some(true))
    })?;
    if reviewed {
        if let Outcome::Written(written) = &imported.outcome {
            return summary::created(stderr, messages, written);
        }
        if let Some(root) = &args.output {
            summary::not_written(stderr, messages, &summary::Rerun::of(args), root, true)?;
            return Err(CliError::Diagnostics);
        }
    }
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
    schema: Option<&CapturedSchema>,
) -> Result<Imported, CliError> {
    import_with_consent(args, schema, |_, _, _| Ok(false))
}

fn import_with_consent(
    args: &ImportArgs,
    schema: Option<&CapturedSchema>,
    consent: impl FnOnce(&ImportReport, &Inputs, Readiness) -> Result<bool, CliError>,
) -> Result<Imported, CliError> {
    let story = Story::find(args.from, &args.inputs)?;
    let mapping = args.mapping.as_deref().map(read_mapping).transpose()?;
    let Converted { report, inputs } = convert(
        &story,
        mapping.as_ref(),
        schema.map(|schema| &schema.model),
        args.game,
    )?;
    let outcome = match (&report.default_block, report.status) {
        (None, _) | (_, ImportStatus::Invalid) => Outcome::Invalid,
        (Some(block), status) => {
            let project = PreparedProject::prepare(&report, &inputs, block, schema, args.game)?;
            match &args.output {
                None => Outcome::Previewed(project.readiness()),
                Some(_)
                    if status == ImportStatus::Partial
                        && !args.accept_partial
                        && !consent(&report, &inputs, project.readiness())? =>
                {
                    Outcome::AwaitingAcceptance(project.readiness())
                }
                Some(root) => Outcome::Written(
                    project.write(root, args.guide_root.as_deref().unwrap_or(root))?,
                ),
            }
        }
    };
    Ok(Imported {
        report,
        inputs,
        outcome,
    })
}

fn load_schema(
    path: Option<&Path>,
    stderr: &mut dyn Write,
    messages: &Messages,
) -> Result<Option<CapturedSchema>, CliError> {
    let Some(path) = path else {
        return Ok(None);
    };
    let (bytes, report) = schema::capture(path)?;
    report_diagnostics(stderr, messages, report.diagnostics.iter())?;
    let (model, _) = report.into_result().map_err(|_| CliError::Diagnostics)?;
    Ok(Some(CapturedSchema { model, bytes }))
}

struct Converted {
    report: ImportReport,
    inputs: Inputs,
}

/// Reads the files and converts them together, writing nothing.
fn convert(
    story: &Story,
    mapping: Option<&FieldMapping>,
    schema: Option<&ProjectSchema>,
    game: Option<Game>,
) -> Result<Converted, CliError> {
    let inputs = Inputs::read(story)?;
    let files = inputs.files();
    let translations = inputs.translations();
    let mut request = ImportRequest::new(inputs.family.into(), &files);
    request.language = inputs.language.as_deref();
    request.translations = &translations;
    request.mapping = mapping;
    request.schema = schema;
    request.writes_game_code = game.is_some();
    let report = recite_import::import(&request).map_err(CliError::Import)?;
    Ok(Converted { report, inputs })
}

/// A folder that doesn't exist yet in the working directory, named after the input or the folder
/// several inputs share.
fn suggested_output(inputs: &[PathBuf]) -> PathBuf {
    let stem = inputs::project_name(inputs).unwrap_or_else(|| "imported".to_owned());
    [stem.clone(), format!("{stem}-recite")]
        .into_iter()
        .chain((2..).map(|number| format!("{stem}-recite-{number}")))
        .map(PathBuf::from)
        .find(|candidate| !candidate.exists())
        .unwrap_or_else(|| PathBuf::from(stem))
}

fn read_mapping(path: &Path) -> Result<FieldMapping, CliError> {
    let text = recite_core::read_text(path).map_err(|source| CliError::Read {
        path: path.to_owned(),
        source,
    })?;
    serde_json::from_str(&text).map_err(CliError::ImportJson)
}
