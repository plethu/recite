use std::io::Write;
use std::path::Path;

use clap::ValueEnum;
use recite_ui::UiArg;

use super::PreparedProject;
use crate::args::{ExportArgs, ExportTarget, OutputFormat};
use crate::diagnostics::report_records;
use crate::error::CliError;
use crate::i18n::{Messages, MsgId};
use crate::shell;

/// What changed or was left out, what each source becomes, and where its scenes start.
pub(super) fn show(
    stderr: &mut dyn Write,
    messages: &Messages,
    project: &PreparedProject,
) -> Result<(), CliError> {
    let report = &project.report;
    let records = report
        .items
        .iter()
        .map(|item| {
            let mut record = item.diagnostic.clone();
            record.span.file = project
                .root
                .join(&record.span.file)
                .to_string_lossy()
                .into_owned();
            record
        })
        .collect::<Vec<_>>();
    if !records.is_empty() {
        report_records(stderr, messages, &records)?;
    }
    let origins = report
        .files
        .iter()
        .flat_map(|file| file.origins.iter().map(move |origin| (file, origin)));
    for (file, origin) in origins {
        let line = messages.format(
            MsgId::CliImportFile,
            [
                ("input", UiArg::from(origin.path.clone())),
                ("output", UiArg::from(file.path.clone())),
                ("blocks", UiArg::from(origin.blocks)),
                ("lines", UiArg::from(origin.lines)),
                ("choices", UiArg::from(origin.choices)),
            ],
        );
        writeln!(stderr, "{line}")?;
    }
    if !report.starts.is_empty() {
        let starts = messages.format(
            MsgId::CliExportStarts,
            [("starts", report.starts.join(", "))],
        );
        writeln!(stderr, "{starts}")?;
    }
    Ok(())
}

pub(super) fn not_written(
    stderr: &mut dyn Write,
    messages: &Messages,
    args: &ExportArgs,
    target: ExportTarget,
    output: &Path,
    partial: bool,
) -> Result<(), CliError> {
    let id = if partial {
        MsgId::CliImportPreviewPartial
    } else {
        MsgId::CliImportPreview
    };
    let command = write_command(args, target, output, partial);
    writeln!(stderr, "{}\n  {command}", messages.text(id))?;
    Ok(())
}

pub(crate) fn write_command(
    args: &ExportArgs,
    target: ExportTarget,
    output: &Path,
    partial: bool,
) -> String {
    let mut words = vec!["recite export".to_owned()];
    let root = &args.selection.project_root;
    if root != Path::new(".") {
        let root_text = root.to_string_lossy();
        let root_word = if root_text.starts_with('-') {
            shell::word(&format!("./{root_text}"))
        } else {
            shell::word(&root_text)
        };
        words.push(root_word);
    }
    words.push(format!("--to {}", target.name()));
    if let Some(game) = args.game.and_then(|game| game.to_possible_value()) {
        words.push(format!("--game {}", game.get_name()));
    }
    if args.format == OutputFormat::Structured {
        words.push("--format structured".to_owned());
    }
    if let Some(id) = &args.invocation_id {
        words.push(format!("--invocation-id={}", shell::word(id)));
    }
    if partial {
        words.push("--accept-partial".to_owned());
    }
    let output = output.to_string_lossy();
    let separator = if output.starts_with('-') { "=" } else { " " };
    words.push(format!("--output{separator}{}", shell::word(&output)));
    words.join(" ")
}
