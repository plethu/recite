//! `recite export`: the dialogue as a script for table reads and recording sessions, in Markdown
//! or HTML, or as a project for another tool.

mod game;
mod html;
mod markdown;
mod project;
mod rows;

use std::io::Write;
use std::path::Path;

use recite_import::ExportFamily;

use crate::args::{ExportArgs, ExportFormat};
use crate::error::{CliError, ProjectExportError};
use crate::fs::{display_path, write_staged};
use crate::i18n::{Messages, MsgId};

use super::script_project::ProjectScript;
pub(crate) use game::ExportGame;

/// What a script is written as, chosen by the output's extension.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum Medium {
    Markdown,
    Html,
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
    match args.format {
        ExportFormat::Script => script(args, stdout, stderr, messages),
        ExportFormat::Ink => project::run(args, ExportFamily::Ink, stderr, messages),
        ExportFormat::Json => project::run(args, ExportFamily::Json, stderr, messages),
        ExportFormat::Twee => project::run(args, ExportFamily::Twee, stderr, messages),
        ExportFormat::Yarn => project::run(args, ExportFamily::Yarn, stderr, messages),
    }
}

fn script(
    args: &ExportArgs,
    stdout: &mut dyn Write,
    stderr: &mut dyn Write,
    messages: &Messages,
) -> Result<(), CliError> {
    let refused = [
        (
            args.accept_partial,
            "--accept-partial",
            "ink, json, twee or yarn",
        ),
        (args.game.is_some(), "--game", project::GAME_FORMATS),
    ];
    if let Some((_, option, format)) = refused.into_iter().find(|(is_given, ..)| *is_given) {
        return Err(ProjectExportError::Option { option, format }.into());
    }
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
        Medium::Markdown => markdown::render(&document),
        Medium::Html => html::render(&document),
    };
    write_staged(output, &contents)?;
    writeln!(
        stderr,
        "{}",
        messages.format(MsgId::CliExportWritten, [("output", display_path(output))])
    )?;
    Ok(())
}
