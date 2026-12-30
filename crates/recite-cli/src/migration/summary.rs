//! The readable result of `recite import`: what needs review, what each file became, and either
//! the command that writes the project or where it was written.
use std::io::Write;
use std::path::{Path, PathBuf};

use clap::ValueEnum;
use recite_core::{DiagnosticRecord, SourceSpan};
use recite_import::{ImportReport, ImportStatus};
use recite_protocol::conversion::Readiness;
use recite_ui::UiArg;

use super::game::GameOutcome;
use super::instructions::Instructions;
use super::{
    Family, Game, ImportArgs, Imported, Inputs, Outcome, Prompt, Written, suggested_output,
};
use crate::diagnostics::{Subject, report_records, report_success};
use crate::error::CliError;
use crate::fs::display_path;
use crate::game_code::WrittenGameCode;
use crate::i18n::{Messages, MsgId};
use crate::shell;

pub(super) fn write(
    stderr: &mut dyn Write,
    messages: &Messages,
    args: &ImportArgs,
    imported: &Imported,
) -> Result<(), CliError> {
    let written = match &imported.outcome {
        Outcome::Written(written) => Some(written.root.as_path()),
        Outcome::Invalid | Outcome::Previewed(_) | Outcome::AwaitingAcceptance(_) => None,
    };
    review(
        stderr,
        messages,
        &imported.report,
        &imported.inputs,
        written,
    )?;
    let partial = imported.report.status == ImportStatus::Partial;
    match &imported.outcome {
        Outcome::Invalid => invalid(stderr, messages),
        Outcome::Previewed(readiness) => {
            preview_readiness(stderr, messages, *readiness)?;
            let output = suggested_output(&args.inputs);
            not_written(stderr, messages, &Rerun::of(args), &output, partial)
        }
        Outcome::AwaitingAcceptance(readiness) => {
            preview_readiness(stderr, messages, *readiness)?;
            let output = args
                .output
                .clone()
                .unwrap_or_else(|| suggested_output(&args.inputs));
            not_written(stderr, messages, &Rerun::of(args), &output, true)
        }
        Outcome::Written(written) => created(stderr, messages, written),
    }
}

/// What needs review, then what each file becomes and the speakers found. `written` is the
/// project folder once the sources are there, so diagnostics in them point into it.
pub(super) fn review(
    stderr: &mut dyn Write,
    messages: &Messages,
    report: &ImportReport,
    inputs: &Inputs,
    written: Option<&Path>,
) -> Result<(), CliError> {
    let records = review_records(report, inputs, written);
    if !records.is_empty() {
        report_records(stderr, messages, &records)?;
    }
    for file in &report.files {
        let input = inputs
            .path_of(&file.file)
            .map_or_else(|| file.file.clone(), display_path);
        let line = messages.format(
            MsgId::CliImportFile,
            [
                ("input", UiArg::from(input)),
                ("output", UiArg::from(file.path.clone())),
                ("blocks", UiArg::from(file.count("block"))),
                ("lines", UiArg::from(file.count("line"))),
                ("choices", UiArg::from(file.count("choice"))),
            ],
        );
        writeln!(stderr, "{line}")?;
    }
    if !report.speakers.is_empty() {
        let speakers = messages.format(
            MsgId::CliImportSpeakers,
            [("speakers", report.speakers.join(", "))],
        );
        writeln!(stderr, "{speakers}")?;
    }
    Ok(())
}

pub(super) fn invalid(stderr: &mut dyn Write, messages: &Messages) -> Result<(), CliError> {
    writeln!(stderr, "{}", messages.text(MsgId::CliImportInvalid))?;
    Ok(())
}

pub(super) fn created(
    stderr: &mut dyn Write,
    messages: &Messages,
    written: &Written,
) -> Result<(), CliError> {
    let root = &written.root;
    let created = messages.format(
        MsgId::CliProjectCreated,
        [("path", display_path(root).as_str())],
    );
    report_success(stderr, messages, Subject::Message(created))?;
    match &written.game {
        GameOutcome::Written(code) => {
            let written = WrittenGameCode {
                path: &root.join(Game::FOLDER),
                handlers: &root.join(code.handlers),
                unfinished_handlers: code.unfinished_handlers,
            };
            written.describe(stderr, messages)?;
        }
        GameOutcome::NotNeeded => {
            writeln!(stderr, "{}", messages.text(MsgId::CliImportNoGameCode))?;
        }
        GameOutcome::NoSchema => {
            writeln!(stderr, "{}", messages.text(MsgId::CliImportNoGameSchema))?;
        }
        GameOutcome::NotAsked => {}
    }
    if written.unconverted_passages > 0 {
        let path = display_path(&root.join(Instructions::FILE_NAME));
        let line = messages.format(
            MsgId::CliImportLeft,
            [
                ("count", UiArg::from(written.unconverted_passages)),
                ("path", UiArg::from(path)),
            ],
        );
        writeln!(stderr, "{line}")?;
    }
    let next = match written.readiness {
        Readiness::Playable => messages.format(
            MsgId::CliProjectNext,
            [("command", shell::play_command(root).as_str())],
        ),
        Readiness::NeedsRepair => messages.text(MsgId::CliImportRepairWritten),
    };
    writeln!(stderr, "{next}")?;
    Ok(())
}

/// The review items and native diagnostics, pointing at the files as the caller named them, and
/// at the written sources once there are any.
fn review_records(
    report: &ImportReport,
    inputs: &Inputs,
    written: Option<&Path>,
) -> Vec<DiagnosticRecord> {
    let locate = |span: &mut SourceSpan| {
        if let Some(input) = inputs.path_of(&span.file) {
            span.file = input.to_string_lossy().into_owned();
        } else if let Some(root) = written
            && report.files.iter().any(|file| file.path == span.file)
        {
            span.file = root.join(&span.file).to_string_lossy().into_owned();
        }
    };
    report
        .items
        .iter()
        .map(|item| &item.diagnostic)
        .chain(&report.native_diagnostics)
        .cloned()
        .map(|mut record| {
            locate(&mut record.span);
            for related in &mut record.related {
                locate(&mut related.span);
            }
            record
        })
        .collect()
}

/// The flags that repeat an import, for the command that writes it.
pub(super) struct Rerun<'a> {
    pub(super) inputs: &'a [PathBuf],
    pub(super) from: Option<Family>,
    pub(super) mapping: Option<&'a Path>,
    pub(super) guide_root: Option<&'a Path>,
    pub(super) schema: Option<&'a Path>,
    pub(super) game: Option<Game>,
}

impl<'a> Rerun<'a> {
    pub(super) fn of(args: &'a ImportArgs) -> Self {
        Self {
            inputs: &args.inputs,
            from: args.from,
            mapping: args.mapping.as_deref(),
            guide_root: args.guide_root.as_deref(),
            schema: args.schema.as_deref(),
            game: args.game,
        }
    }

    fn command(&self, output: &Path, accept_partial: bool) -> String {
        let mut words = vec!["recite".to_owned(), "import".to_owned()];
        words.extend(
            self.inputs
                .iter()
                .map(|input| shell::word(&display_path(input))),
        );
        if let Some(family) = self.from.and_then(|family| family.to_possible_value()) {
            words.extend(["--from".to_owned(), family.get_name().to_owned()]);
        }
        for (flag, path) in [
            ("--mapping", self.mapping),
            ("--schema", self.schema),
            ("--guide-root", self.guide_root),
        ] {
            if let Some(path) = path {
                words.extend([flag.to_owned(), shell::word(&display_path(path))]);
            }
        }
        if let Some(game) = self.game.and_then(|game| game.to_possible_value()) {
            words.extend(["--game".to_owned(), game.get_name().to_owned()]);
        }
        if accept_partial {
            words.push("--accept-partial".to_owned());
        }
        words.extend(["--output".to_owned(), shell::word(&display_path(output))]);
        words.join(" ")
    }
}

/// Says nothing was written and gives the command that writes the project to `output`.
pub(super) fn not_written(
    stderr: &mut dyn Write,
    messages: &Messages,
    rerun: &Rerun<'_>,
    output: &Path,
    partial: bool,
) -> Result<(), CliError> {
    let id = if partial {
        MsgId::CliImportPreviewPartial
    } else {
        MsgId::CliImportPreview
    };
    writeln!(stderr, "{}", messages.text(id))?;
    writeln!(stderr, "  {}", rerun.command(output, partial))?;
    Ok(())
}

pub(super) fn preview_readiness(
    output: &mut dyn Write,
    messages: &Messages,
    readiness: Readiness,
) -> Result<(), CliError> {
    let id = match readiness {
        Readiness::Playable => MsgId::CliImportPlayable,
        Readiness::NeedsRepair => MsgId::CliImportNeedsRepair,
    };
    writeln!(output, "{}", messages.text(id))?;
    Ok(())
}

pub(super) fn confirm_partial(
    prompt: &mut Prompt<'_>,
    report: &ImportReport,
    readiness: Readiness,
) -> Result<Option<bool>, CliError> {
    match readiness {
        Readiness::Playable => {
            let count = report.items.len() + report.native_diagnostics.len();
            let question = prompt
                .messages
                .format(MsgId::CliImportGuideWritePartial, [("count", count)]);
            prompt.confirm(&question, true)
        }
        Readiness::NeedsRepair => {
            let question = prompt.messages.text(MsgId::CliImportGuideWriteRepair);
            prompt.confirm(&question, false)
        }
    }
}
