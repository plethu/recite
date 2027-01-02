pub(crate) use export::ExportGame;
use std::io::{IsTerminal, Write};
use std::path::{Path, PathBuf};

use crate::args::{Command, CompileArgs, ExplainArgs, ExtractArgs, RuntimeArgs, TraceArgs};
use crate::diagnostics::{Subject, report_diagnostics, report_success};
use crate::dialogue_locale::LoadedDialoguePreview;
use crate::error::{CliError, ProjectDefaultError};
use crate::fs::{
    LooseKeys, SourceSet, compile_options, load_optional_schema, project_here_or,
    reject_output_input_alias, warn_keyed_choices, warn_schema_choice, write_staged,
    write_staged_asset,
};
use crate::i18n::{Messages, MsgId};
use crate::ink::Ink;
use crate::play::run_play_command;
use crate::runtime_fixture::{
    RuntimeFixtureOptions, RuntimeInputs, dialogue_preview_from_fixture, execute_runtime_fixture,
    materialize_fixture_dialogue,
};
use crate::watch::run_watch_command;
use recite_compiler::{
    compile::CompileRequest,
    pot::{extract_pot, extract_pot_with_schema},
};
use recite_core::{DiagnosticCode, explain_diagnostic_code, suggest_diagnostic_code};

#[cfg(feature = "bench")]
mod bench;
pub(crate) mod block;
mod catalog;
mod coverage;
mod edit_project;
pub(crate) mod export;
pub(crate) mod fmt;
mod id;
mod new;
mod project;
mod project_files;
pub(crate) mod prose;
pub(crate) mod publish_conversion;
mod recording;
mod report;
pub(crate) mod save;
mod schema;
mod script_project;
mod stats;
pub(crate) mod upgrade;
mod validate;
#[cfg(feature = "bench")]
use bench::bench_command;

/// What `recite bench` says in a build without the `bench` feature, such as a release binary.
#[cfg(not(feature = "bench"))]
fn bench_command(_: crate::args::BenchArgs, _: &mut dyn Write) -> Result<(), CliError> {
    Err(CliError::Bench {
        message: "this recite was built without `recite bench`; install it with `cargo install recite --features bench`".to_owned(),
    })
}

pub(crate) fn run_command(
    command: Command,
    stdout: &mut dyn Write,
    stderr: &mut dyn Write,
    messages: &Messages,
) -> Result<(), CliError> {
    match dispatch(command, stdout, stderr, messages) {
        Err(CliError::IncompleteProject(diagnostics)) => {
            report_diagnostics(stderr, messages, diagnostics.iter())?;
            Err(CliError::Diagnostics)
        }
        result => result,
    }
}

fn dispatch(
    command: Command,
    stdout: &mut dyn Write,
    stderr: &mut dyn Write,
    messages: &Messages,
) -> Result<(), CliError> {
    match command {
        Command::New(args) => new::run(args, stderr, messages),
        Command::Validate(args) => validate::run(&args, stderr, messages),
        Command::Prose(command) => prose::run(command, stderr, messages),
        Command::Fmt(args) => fmt::run(&args, stderr, messages),
        Command::Compile(args) => compile_command(&args, stderr, messages),
        Command::Extract(args) => extract_command(args, stdout, stderr, messages),
        Command::Catalog(command) => catalog::run(command, stdout, stderr, messages),
        Command::Recording(command) => recording::run(command, stdout, stderr, messages),
        Command::Id(command) => id::run(command, stderr, messages),
        Command::Block(command) => block::run(command, stderr, messages),
        Command::Schema(command) => schema::run(command, stdout, stderr, messages),
        Command::Project(command) => project::run(command, stderr, messages),
        Command::Upgrade(args) => upgrade::run(&args, stderr, messages),
        Command::Save(command) => save::run(command, stdout, stderr, messages),
        Command::Explain(args) => explain_command(&args, stdout, messages),
        Command::Lsp { .. } => {
            Err(std::io::Error::other("the language server requires access to stdio").into())
        }
        Command::Watch(args) => run_watch_command(args, stderr, messages),
        Command::Run(args) => runtime_command(&args, RuntimeOutput::Run, stdout, stderr, messages),
        Command::Trace(args) => trace_command(&args, stdout, stderr, messages),
        Command::Coverage(args) => coverage::run(&args, stdout, stderr, messages),
        Command::Report(args) => report::run(&args, stdout, stderr, messages),
        Command::Export(args) => export::run(&args, stdout, stderr, messages),
        Command::Stats(args) => stats::run(&args, stdout, stderr, messages),
        Command::Play(args) => run_play_command(args, stdout, stderr),
        Command::Bench(args) => bench_command(args, stdout),
        Command::Completions(args) => {
            let mut command = crate::cli_help::completion_command();
            clap_complete::generate(args.shell, &mut command, "recite", stdout);
            Ok(())
        }
        Command::Import(args) => crate::migration::run(&args, stderr, messages),
        Command::PublishConversion(args) => Ok(publish_conversion::run(args, stdout)?),
    }
}

fn explain_command(
    args: &ExplainArgs,
    stdout: &mut dyn Write,
    messages: &Messages,
) -> Result<(), CliError> {
    let code =
        DiagnosticCode::new(args.code.clone()).map_err(|_| CliError::DiagnosticCodeMalformed {
            suggestion: diagnostic_code_suggestion(&args.code),
            code: args.code.clone(),
        })?;
    let explanation =
        explain_diagnostic_code(&code).ok_or_else(|| CliError::DiagnosticCodeUnknown {
            suggestion: diagnostic_code_suggestion(&args.code),
            code: args.code.clone(),
        })?;

    // A heading line, the meaning as a paragraph, then two short lists the reader can act on.
    let ink = Ink::stdout();
    writeln!(
        stdout,
        "{}  {}",
        ink.strong(messages.format(
            MsgId::ExplainCode,
            [("code", explanation.code.as_str().to_owned())]
        )),
        ink.teal(messages.format(
            MsgId::ExplainCategory,
            [("category", explanation.category.as_str().to_owned())]
        ))
    )?;
    writeln!(stdout)?;
    writeln!(
        stdout,
        "{}",
        messages.format(
            MsgId::ExplainMeaning,
            [("meaning", explanation.meaning.to_owned())]
        )
    )?;
    for (heading, items) in [
        (MsgId::ExplainCommonCauses, explanation.common_causes),
        (MsgId::ExplainHowToFix, explanation.remediation),
    ] {
        writeln!(stdout)?;
        writeln!(stdout, "{}", ink.teal_strong(messages.text(heading)))?;
        for item in items {
            writeln!(
                stdout,
                "{}",
                messages.format(MsgId::ExplainListItem, [("item", item.to_string())])
            )?;
        }
    }
    Ok(())
}

fn diagnostic_code_suggestion(input: &str) -> Option<String> {
    suggest_diagnostic_code(input).map(|explanation| explanation.code.as_str().to_owned())
}

fn compile_command(
    args: &CompileArgs,
    stderr: &mut dyn Write,
    messages: &Messages,
) -> Result<(), CliError> {
    let Some(output) = &args.output else {
        return compile_project_here(args, stderr, messages);
    };
    let compiled = write_compiled(
        &args.paths,
        args.schema.as_deref(),
        output,
        stderr,
        messages,
    )?;
    if compiled.reported_diagnostics == 0 {
        report_success(
            stderr,
            messages,
            Subject::Compiled {
                files: compiled.files,
                output,
            },
        )?;
    }
    Ok(())
}

/// Rebuilds the scene assets of the project around the working directory, as the manifest
/// names them. Sources or a schema of the caller's own need `--output` instead.
fn compile_project_here(
    args: &CompileArgs,
    stderr: &mut dyn Write,
    messages: &Messages,
) -> Result<(), CliError> {
    if !args.paths.is_empty() || args.schema.is_some() {
        return Err(ProjectDefaultError::OutputRequired.into());
    }
    let project = project_here_or(ProjectDefaultError::OutputRequired)?;
    crate::watch::build_project_once(&project, stderr, messages)
}

struct Compiled {
    files: usize,
    reported_diagnostics: usize,
}

/// Compiles the sources to `output`, reporting their diagnostics but not the success.
fn write_compiled(
    paths: &[PathBuf],
    schema: Option<&Path>,
    output: &Path,
    stderr: &mut dyn Write,
    messages: &Messages,
) -> Result<Compiled, CliError> {
    let sources = SourceSet::read(paths, LooseKeys::OutputRoot(output))?;
    reject_output_input_alias(output, &sources.named_paths())?;
    let choice = sources.effective_schema(schema)?;
    warn_schema_choice(stderr, messages, &choice)?;
    let schema = load_optional_schema(choice.path.as_deref(), stderr, messages)?;
    let options = compile_options(sources.asset_id(output), schema.as_ref())?;
    let inputs = sources.named_inputs();
    let mut report = CompileRequest::new(inputs, options, schema.as_ref()).asset_bytes()?;
    sources.relocate(&mut report.diagnostics);

    let reported = report_diagnostics(stderr, messages, report.diagnostics.iter())?;
    let Some(bytes) = report.bytes else {
        return Err(CliError::Diagnostics);
    };
    write_staged_asset(output, &bytes)?;
    Ok(Compiled {
        files: sources.named.len(),
        reported_diagnostics: reported,
    })
}

fn extract_command(
    args: ExtractArgs,
    stdout: &mut dyn Write,
    stderr: &mut dyn Write,
    messages: &Messages,
) -> Result<(), CliError> {
    let sources = SourceSet::read(&args.paths, LooseKeys::AsTyped)?;
    if let Some(output) = &args.output {
        reject_output_input_alias(output, &sources.named_paths())?;
    }
    let choice = sources.effective_schema(args.schema.as_deref())?;
    warn_schema_choice(stderr, messages, &choice)?;
    let schema = load_optional_schema(choice.path.as_deref(), stderr, messages)?;
    let inputs = sources.named_inputs();
    let mut report = if let Some(schema) = &schema {
        extract_pot_with_schema(inputs, schema)
    } else {
        extract_pot(inputs)
    };
    sources.relocate(&mut report.diagnostics);

    let reported = report_diagnostics(stderr, messages, report.diagnostics.iter())?;
    let Some(catalog) = report.catalog else {
        return Err(CliError::Diagnostics);
    };

    let pot = catalog.to_pot_string();
    if let Some(output) = args.output {
        write_staged(&output, &pot)?;
        if reported == 0 {
            report_success(
                stderr,
                messages,
                Subject::Extracted {
                    entries: catalog.entries.len(),
                    output: &output,
                },
            )?;
        }
    } else {
        stdout.write_all(pot.as_bytes())?;
    }
    Ok(())
}

fn runtime_command(
    args: &RuntimeArgs,
    output: RuntimeOutput,
    stdout: &mut dyn Write,
    stderr: &mut dyn Write,
    messages: &Messages,
) -> Result<(), CliError> {
    runtime_command_with_options(
        args,
        output,
        RuntimeFixtureOptions::default(),
        stdout,
        stderr,
        messages,
    )
}

fn trace_command(
    args: &TraceArgs,
    stdout: &mut dyn Write,
    stderr: &mut dyn Write,
    messages: &Messages,
) -> Result<(), CliError> {
    runtime_command_with_options(
        &args.runtime,
        RuntimeOutput::Trace,
        RuntimeFixtureOptions {
            metrics: args.metrics,
        },
        stdout,
        stderr,
        messages,
    )
}

fn runtime_command_with_options(
    args: &RuntimeArgs,
    output: RuntimeOutput,
    options: RuntimeFixtureOptions,
    stdout: &mut dyn Write,
    stderr: &mut dyn Write,
    messages: &Messages,
) -> Result<(), CliError> {
    let inputs = RuntimeInputs::resolve(args)?;
    let asset = materialize_fixture_dialogue(&inputs.asset)?;
    let fixture = recite_fixture::load_fixture(&inputs.fixture)?;
    warn_keyed_choices(&inputs.fixture, &fixture, stderr, messages)?;
    let dialogue_preview = dialogue_preview_from_fixture(&fixture)?
        .map(LoadedDialoguePreview::load)
        .transpose()?;
    let execution = execute_runtime_fixture(
        &asset,
        &inputs.block,
        &fixture,
        dialogue_preview
            .as_ref()
            .map(LoadedDialoguePreview::traversal_preview),
        dialogue_preview
            .as_ref()
            .map(LoadedDialoguePreview::locale_fallbacks),
        options,
        messages,
    )?;

    match output {
        RuntimeOutput::Run => {
            let ink = Ink::stdout();
            let columns = std::io::stdout()
                .is_terminal()
                .then(|| crossterm::terminal::size().ok())
                .flatten()
                .map(|(width, _)| usize::from(width));
            execution.run.write(stdout, messages, ink, columns)?;
        }
        RuntimeOutput::Trace => {
            serde_json::to_writer_pretty(&mut *stdout, &execution.trace)
                .map_err(CliError::TraceJson)?;
            writeln!(stdout)?;
        }
    }

    Ok(())
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum RuntimeOutput {
    Run,
    Trace,
}
