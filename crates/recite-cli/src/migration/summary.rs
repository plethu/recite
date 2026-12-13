//! The readable result of `recite import`: what needs review, what each file became, and either
//! the command that writes the project or where it was written.
use std::io::Write;
use std::path::{Path, PathBuf};

use clap::ValueEnum;
use recite_core::{DiagnosticRecord, SourceSpan};
use recite_import::ImportStatus;
use recite_ui::UiArg;

use super::{ImportArgs, Imported, Outcome};
use crate::diagnostics::{Subject, report_records, report_success};
use crate::error::CliError;
use crate::fs::display_path;
use crate::i18n::{Messages, MsgId};
use crate::shell;

pub(super) fn write(
    stderr: &mut dyn Write,
    messages: &Messages,
    args: &ImportArgs,
    imported: &Imported,
) -> Result<(), CliError> {
    let records = review_records(imported);
    if !records.is_empty() {
        report_records(stderr, messages, &records)?;
    }
    let report = &imported.report;
    for file in &report.files {
        let input = imported
            .inputs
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
    let partial = report.status == ImportStatus::Partial;
    match &imported.outcome {
        Outcome::Invalid => writeln!(stderr, "{}", messages.text(MsgId::CliImportInvalid))?,
        Outcome::Previewed => {
            let id = if partial {
                MsgId::CliImportPreviewPartial
            } else {
                MsgId::CliImportPreview
            };
            writeln!(stderr, "{}", messages.text(id))?;
            let command = write_command(args, &suggested_output(args), partial);
            writeln!(stderr, "  {command}")?;
        }
        Outcome::AwaitingAcceptance => {
            writeln!(stderr, "{}", messages.text(MsgId::CliImportPreviewPartial))?;
            if let Some(output) = &args.output {
                writeln!(stderr, "  {}", write_command(args, output, true))?;
            }
        }
        Outcome::Written(root) => {
            let created = messages.format(
                MsgId::CliProjectCreated,
                [("path", display_path(root).as_str())],
            );
            report_success(stderr, messages, Subject::Message(created))?;
            let next = messages.format(
                MsgId::CliProjectNext,
                [("command", shell::play_command(root).as_str())],
            );
            writeln!(stderr, "{next}")?;
        }
    }
    Ok(())
}

/// The review items and native diagnostics, pointing at the files as the caller named them, and
/// at the written sources once there are any.
fn review_records(imported: &Imported) -> Vec<DiagnosticRecord> {
    let written = match &imported.outcome {
        Outcome::Written(root) => Some(root.as_path()),
        Outcome::Invalid | Outcome::Previewed | Outcome::AwaitingAcceptance => None,
    };
    let report = &imported.report;
    let locate = |span: &mut SourceSpan| {
        if let Some(input) = imported.inputs.path_of(&span.file) {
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

fn write_command(args: &ImportArgs, output: &Path, accept_partial: bool) -> String {
    let mut words = vec!["recite".to_owned(), "import".to_owned()];
    words.extend(
        args.inputs
            .iter()
            .map(|input| shell::word(&display_path(input))),
    );
    if let Some(family) = args.from.to_possible_value() {
        words.extend(["--from".to_owned(), family.get_name().to_owned()]);
    }
    for (flag, path) in [("--mapping", &args.mapping), ("--schema", &args.schema)] {
        if let Some(path) = path {
            words.extend([flag.to_owned(), shell::word(&display_path(path))]);
        }
    }
    if accept_partial {
        words.push("--accept-partial".to_owned());
    }
    words.extend(["--output".to_owned(), shell::word(&display_path(output))]);
    words.join(" ")
}

/// A new folder in the working directory named after the first input.
fn suggested_output(args: &ImportArgs) -> PathBuf {
    let stem = args
        .inputs
        .first()
        .and_then(|input| input.file_stem())
        .map_or_else(
            || "imported".to_owned(),
            |stem| stem.to_string_lossy().into_owned(),
        );
    let named = PathBuf::from(&stem);
    if named.exists() {
        PathBuf::from(format!("{stem}-recite"))
    } else {
        named
    }
}
