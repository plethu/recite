//! `recite export --format script`: the dialogue as a script for table reads and recording
//! sessions, in Markdown, HTML or PDF.

mod html;
mod markdown;
mod pdf;
mod rows;

use std::io::Write;
use std::path::Path;

use crate::args::{ExportArgs, ExportFormat};
use crate::error::CliError;
use crate::fs::{display_path, write_staged};
use crate::i18n::{Messages, MsgId};

use super::script_project::ProjectScript;

/// What a script is written as, chosen by the output's extension.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum Medium {
    Markdown,
    Html,
    Pdf,
}

impl Medium {
    fn of(output: &Path) -> Result<Self, CliError> {
        let extension = output
            .extension()
            .and_then(|extension| extension.to_str())
            .map(str::to_ascii_lowercase);
        match extension.as_deref() {
            Some("md" | "markdown") => Ok(Self::Markdown),
            Some("html" | "htm") => Ok(Self::Html),
            Some("pdf") => Ok(Self::Pdf),
            _ => Err(CliError::ExportOutput {
                output: output.to_owned(),
            }),
        }
    }
}

pub(super) fn run(
    args: &ExportArgs,
    stdout: &mut dyn Write,
    stderr: &mut dyn Write,
    messages: &Messages,
) -> Result<(), CliError> {
    let ExportFormat::Script = args.format;
    let destination = args
        .output
        .as_deref()
        .map(|output| Medium::of(output).map(|medium| (output, medium)))
        .transpose()?;
    let project = ProjectScript::load(&args.selection, stderr, messages)?;
    let document = rows::document(&project, messages);
    let Some((output, medium)) = destination else {
        stdout.write_all(markdown::render(&document).as_bytes())?;
        return Ok(());
    };
    let contents = match medium {
        Medium::Markdown => markdown::render(&document).into_bytes(),
        Medium::Html => html::render(&document).into_bytes(),
        Medium::Pdf => pdf::render(&document, messages)?,
    };
    write_staged(output, &contents)?;
    writeln!(
        stderr,
        "{}",
        messages.format(MsgId::CliExportWritten, [("output", display_path(output))])
    )?;
    Ok(())
}
