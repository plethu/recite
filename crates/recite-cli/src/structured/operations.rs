use std::path::Path;

use recite_compiler::{compile::CompileRequest, pot::PotExtractionReport};
use recite_core::schema::ProjectSchema;

use crate::args::{
    BlockCommand, Command, CompileArgs, ExportSchemaArgs, ExtractArgs, IdCommand, ProjectCommand,
    ProseCheckArgs, ProseCommand, RenameBlockArgs, RuntimeArgs, SchemaCommand, ValidateArgs,
};
use crate::commands::block::{RenameOutcome, rename as rename_block};
use crate::commands::prose::check_prose;
use crate::error::{CliError, ProjectDefaultError};
use crate::fs::{
    LooseKeys, SourceSet, compile_options, load_schema, reject_output_input_alias,
    validate_sources, write_staged,
};
use crate::runtime_fixture::{
    RuntimeFixtureOptions, RuntimeInputs, dialogue_preview_from_fixture, execute_runtime_fixture,
    load_compiled_asset, trace_document,
};

use super::command::StructuredCommand;
use super::errors::ErrorOperation;

use super::data::{
    CatalogEntry, ContentDiagnosticData, ProseFixRecord, StructuredOutcome, SuccessData,
    artifact_metadata, diagnostic_records,
};
use crate::schema_inspection::machine_path;

mod fmt;
mod import;

pub(super) struct CommandFailure {
    pub(super) error: Box<CliError>,
    pub(super) operation: ErrorOperation,
    pub(super) path: Option<std::path::PathBuf>,
}

impl CommandFailure {
    fn new(error: CliError, operation: ErrorOperation, path: Option<std::path::PathBuf>) -> Self {
        Self {
            error: Box::new(error),
            operation,
            path,
        }
    }
}

pub(super) fn execute(command: Command) -> Result<StructuredOutcome, CommandFailure> {
    match command {
        Command::Prose(ProseCommand::Check(args)) => {
            let path = args.paths.first().cloned();
            prose_check(&args).map_err(|error| {
                CommandFailure::new(error, StructuredCommand::ProseCheck.operation(), path)
            })
        }
        Command::Fmt(args) => {
            let path = args.paths.first().cloned();
            fmt::run(&args).map_err(|error| {
                CommandFailure::new(error, StructuredCommand::Fmt.operation(), path)
            })
        }
        Command::Validate(args) => {
            let path = args.paths.first().cloned();
            validate(&args).map_err(|error| {
                CommandFailure::new(error, StructuredCommand::Validate.operation(), path)
            })
        }
        Command::Compile(args) => {
            let path = args.output.clone().or_else(|| args.paths.first().cloned());
            compile(&args).map_err(|error| {
                CommandFailure::new(error, StructuredCommand::Compile.operation(), path)
            })
        }
        Command::Schema(SchemaCommand::Export(args)) => {
            let path = Some(args.output.clone());
            export_schema(&args).map_err(|error| {
                CommandFailure::new(error, StructuredCommand::SchemaExport.operation(), path)
            })
        }
        Command::Block(BlockCommand::Rename(args)) => {
            let path = args.paths.first().cloned();
            block_rename(&args).map_err(|error| {
                CommandFailure::new(error, StructuredCommand::BlockRename.operation(), path)
            })
        }
        Command::Extract(args) => {
            let path = args.output.clone().or_else(|| args.paths.first().cloned());
            extract(&args).map_err(|error| {
                CommandFailure::new(error, StructuredCommand::Extract.operation(), path)
            })
        }
        Command::Import(args) => {
            let path = args.output.clone().or_else(|| args.inputs.first().cloned());
            import::run(&args).map_err(|error| {
                CommandFailure::new(error, StructuredCommand::Import.operation(), path)
            })
        }
        Command::Run(args) => runtime(
            &args,
            StructuredCommand::Run,
            RuntimeFixtureOptions::default(),
        ),
        Command::Trace(args) => runtime(
            &args.runtime,
            StructuredCommand::Trace,
            RuntimeFixtureOptions {
                metrics: args.metrics,
            },
        ),
        // Watch is a streaming lifecycle handled before this finite dispatcher. The rest are
        // human-only; listing them keeps a new command from silently landing here.
        Command::Watch(_)
        | Command::Id(
            IdCommand::Check(_)
            | IdCommand::Assign(_)
            | IdCommand::Rename(_)
            | IdCommand::Reassign(_),
        )
        | Command::Catalog(_)
        | Command::Coverage(_)
        | Command::Recording(_)
        | Command::Schema(SchemaCommand::Inspect(_) | SchemaCommand::Check(_))
        | Command::Project(ProjectCommand::Validate(_) | ProjectCommand::Upgrade(_))
        | Command::Save(_)
        | Command::New(_)
        | Command::Explain(_)
        | Command::Play(_)
        | Command::Bench(_)
        | Command::Completions(_) => Err(CommandFailure::new(
            CliError::MalformedCompiledAsset {
                reason: "structured protocol was requested for an unsupported command".to_owned(),
            },
            ErrorOperation::Dispatch,
            None,
        )),
    }
}

fn prose_check(args: &ProseCheckArgs) -> Result<StructuredOutcome, CliError> {
    let report = check_prose(&args.paths)?;
    let diagnostics = diagnostic_records(&report.diagnostics)?;
    let fixes = report
        .fixes
        .into_iter()
        .map(|(diagnostic, file, edit)| ProseFixRecord {
            diagnostic,
            file,
            start_byte: edit.range.start,
            end_byte: edit.range.end,
            replacement: edit.replacement,
        })
        .collect();
    Ok(if diagnostics.is_empty() {
        StructuredOutcome::success(SuccessData::ProseCheck { diagnostics, fixes })
    } else {
        StructuredOutcome::content_diagnostics(ContentDiagnosticData::ProseCheck {
            diagnostics,
            fixes,
        })
    })
}

fn export_schema(args: &ExportSchemaArgs) -> Result<StructuredOutcome, CliError> {
    match crate::schema_export::prepare(args)? {
        crate::schema_export::PreparedExport::Ready(json) => {
            crate::schema_export::write(&args.output, &json)?;
            let artifact = artifact_metadata(&args.output)?;
            Ok(StructuredOutcome::success(SuccessData::ExportSchema {
                diagnostics: Vec::new(),
                artifact,
            }))
        }
        crate::schema_export::PreparedExport::Diagnostics(diagnostics) => Ok(
            StructuredOutcome::content_diagnostics(ContentDiagnosticData::ExportSchema {
                diagnostics: diagnostic_records(&diagnostics)?,
            }),
        ),
    }
}

/// The file a failed run was reading: the fixture for a fixture or locale error, else the asset.
fn runtime_failure_path(error: &CliError, inputs: &RuntimeInputs) -> std::path::PathBuf {
    match error {
        CliError::Core(_)
        | CliError::DialogueCatalogMissingLocale
        | CliError::DialogueCatalogSpecInvalid { .. }
        | CliError::DialogueLocaleInvalid { .. }
        | CliError::FixtureChoiceIndexOutOfRange { .. }
        | CliError::FixtureChoiceNotInPrompt { .. }
        | CliError::AmbiguousFixtureChoice { .. }
        | CliError::MissingFixtureChoice { .. } => inputs.fixture.clone(),
        _ => inputs.asset.clone(),
    }
}

fn validate(args: &ValidateArgs) -> Result<StructuredOutcome, CliError> {
    let sources = SourceSet::read(&args.paths, LooseKeys::AsTyped)?;
    let choice = sources.effective_schema(args.schema.as_deref());
    if choice.path.is_none() && matches!(args.only, Some(crate::args::ValidateOnly::Metadata)) {
        return Err(ProjectDefaultError::SchemaRequired.into());
    }
    let schema = match schema_or_diagnostics(choice.path.as_deref())? {
        SchemaLoad::Loaded(schema) => schema,
        SchemaLoad::Diagnostics(diagnostics) => {
            return Ok(StructuredOutcome::content_diagnostics(
                ContentDiagnosticData::Validate { diagnostics },
            ));
        }
    };
    let inputs = validate_sources(&sources, schema.as_deref())?;
    let diagnostics = match args.only {
        Some(only) => inputs.into_category(only.category()),
        None => inputs.into_all(),
    };
    let records = diagnostic_records(&diagnostics)?;
    Ok(if records.is_empty() {
        StructuredOutcome::success(SuccessData::Validate {
            diagnostics: records,
        })
    } else {
        StructuredOutcome::content_diagnostics(ContentDiagnosticData::Validate {
            diagnostics: records,
        })
    })
}

fn compile(args: &CompileArgs) -> Result<StructuredOutcome, CliError> {
    let Some(output) = &args.output else {
        return Err(ProjectDefaultError::StructuredOutputRequired.into());
    };
    let sources = SourceSet::read(&args.paths, LooseKeys::OutputRoot(output))?;
    reject_output_input_alias(output, &sources.named_paths())?;
    let inputs = sources.named_inputs();
    let choice = sources.effective_schema(args.schema.as_deref());
    let schema = match schema_or_diagnostics(choice.path.as_deref())? {
        SchemaLoad::Loaded(schema) => schema,
        SchemaLoad::Diagnostics(diagnostics) => {
            return Ok(StructuredOutcome::content_diagnostics(
                ContentDiagnosticData::Compile { diagnostics },
            ));
        }
    };
    let options = compile_options(sources.asset_id(output), schema.as_deref())?;
    let mut report = CompileRequest::new(inputs, options, schema.as_deref()).messagepack()?;
    sources.relocate(&mut report.diagnostics);
    let diagnostics = diagnostic_records(&report.diagnostics)?;
    let Some(messagepack) = report.messagepack else {
        return Ok(StructuredOutcome::content_diagnostics(
            ContentDiagnosticData::Compile { diagnostics },
        ));
    };

    write_artifact(output, &messagepack)?;
    let artifact = artifact_metadata(output)?;
    Ok(StructuredOutcome::success(SuccessData::Compile {
        diagnostics,
        artifact,
    }))
}

fn block_rename(args: &RenameBlockArgs) -> Result<StructuredOutcome, CliError> {
    // Structured mode writes only protocol records, so discovery diagnostics go nowhere.
    let outcome = rename_block(args, &mut std::io::sink(), &crate::default_messages())?;
    match outcome {
        RenameOutcome::Renamed(renamed) => {
            Ok(StructuredOutcome::success(SuccessData::BlockRename {
                from: renamed.from,
                to: renamed.to,
                edited: renamed
                    .edited
                    .iter()
                    .map(|path| machine_path(path))
                    .collect(),
            }))
        }
        RenameOutcome::Diagnostics(diagnostics) => Ok(StructuredOutcome::content_diagnostics(
            ContentDiagnosticData::BlockRename {
                diagnostics: diagnostic_records(&diagnostics)?,
            },
        )),
    }
}

fn extract(args: &ExtractArgs) -> Result<StructuredOutcome, CliError> {
    let sources = SourceSet::read(&args.paths, LooseKeys::AsTyped)?;
    if let Some(output) = &args.output {
        reject_output_input_alias(output, &sources.named_paths())?;
    }
    let inputs = sources.named_inputs();
    let choice = sources.effective_schema(args.schema.as_deref());
    let schema = match schema_or_diagnostics(choice.path.as_deref())? {
        SchemaLoad::Loaded(schema) => schema,
        SchemaLoad::Diagnostics(diagnostics) => {
            return Ok(StructuredOutcome::content_diagnostics(
                ContentDiagnosticData::Extract { diagnostics },
            ));
        }
    };
    let mut report = match schema.as_deref() {
        Some(schema) => recite_compiler::pot::extract_pot_with_schema(inputs, schema),
        None => recite_compiler::pot::extract_pot(inputs),
    };
    sources.relocate(&mut report.diagnostics);
    extract_report(report, args.output.as_deref())
}

enum SchemaLoad {
    Loaded(Option<Box<ProjectSchema>>),
    Diagnostics(Vec<recite_core::DiagnosticRecord>),
}

fn schema_or_diagnostics(schema_path: Option<&Path>) -> Result<SchemaLoad, CliError> {
    let Some(schema_path) = schema_path else {
        return Ok(SchemaLoad::Loaded(None));
    };
    let loaded = load_schema(schema_path)?;
    if loaded.diagnostics.is_empty() {
        return Ok(SchemaLoad::Loaded(loaded.schema.map(Box::new)));
    }
    Ok(SchemaLoad::Diagnostics(diagnostic_records(
        &loaded.diagnostics,
    )?))
}

fn extract_report(
    report: PotExtractionReport,
    output: Option<&Path>,
) -> Result<StructuredOutcome, CliError> {
    let diagnostics = diagnostic_records(&report.diagnostics)?;
    let Some(catalog) = report.catalog else {
        return Ok(StructuredOutcome::content_diagnostics(
            ContentDiagnosticData::Extract { diagnostics },
        ));
    };

    if let Some(output) = output {
        write_artifact(output, catalog.to_pot_string().as_bytes())?;
        let artifact = artifact_metadata(output)?;
        return Ok(StructuredOutcome::success(SuccessData::ExtractArtifact {
            diagnostics,
            artifact,
        }));
    }

    let entries = catalog
        .entries
        .iter()
        .map(CatalogEntry::from)
        .collect::<Vec<_>>();
    Ok(StructuredOutcome::success(SuccessData::ExtractEntries {
        diagnostics,
        entries,
    }))
}

/// Runs the given or project-default inputs; a failure to find them names the asset passed.
fn runtime(
    args: &RuntimeArgs,
    command: StructuredCommand,
    options: RuntimeFixtureOptions,
) -> Result<StructuredOutcome, CommandFailure> {
    let inputs = RuntimeInputs::resolve(args)
        .map_err(|error| CommandFailure::new(error, command.operation(), args.asset.clone()))?;
    run_inputs(&inputs, options).map_err(|error| {
        let path = runtime_failure_path(&error, &inputs);
        CommandFailure::new(error, command.operation(), Some(path))
    })
}

fn run_inputs(
    inputs: &RuntimeInputs,
    options: RuntimeFixtureOptions,
) -> Result<StructuredOutcome, CliError> {
    let asset = load_compiled_asset(&inputs.asset)?;
    let fixture = recite_fixture::load_fixture(&inputs.fixture)?;
    let dialogue_preview = dialogue_preview_from_fixture(&fixture)?
        .map(crate::dialogue_locale::LoadedDialoguePreview::load)
        .transpose()?;
    let execution = execute_runtime_fixture(
        &asset,
        &inputs.block,
        &fixture,
        dialogue_preview
            .as_ref()
            .map(crate::dialogue_locale::LoadedDialoguePreview::traversal_preview),
        dialogue_preview
            .as_ref()
            .map(crate::dialogue_locale::LoadedDialoguePreview::locale_fallbacks),
        options,
        &crate::default_messages(),
    )?;
    Ok(StructuredOutcome::success(SuccessData::Runtime {
        trace: trace_document(execution),
    }))
}

fn write_artifact(output: &Path, contents: &[u8]) -> Result<(), CliError> {
    write_staged(output, contents).map_err(|error| match error {
        CliError::Write { source, .. } => CliError::Write {
            path: output.to_owned(),
            source,
        },
        error => error,
    })
}
