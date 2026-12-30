//! `recite export`: the dialogue as a script for table reads and recording sessions, in Markdown
//! or HTML, or as a project for another tool.

mod game;
mod html;
mod markdown;
mod project;
mod rows;

use std::io::{self, BufRead, IsTerminal, Write};
use std::path::Path;

use clap::ValueEnum;
use recite_core::Diagnostic;
use recite_import::ExportFamily;

use crate::args::{ExportArgs, ExportTarget, OutputFormat};
use crate::diagnostics::report_diagnostics;
use crate::error::{CliError, ProjectExportError};
use crate::fs::{display_path, write_staged};
use crate::i18n::{Messages, MsgId};
use crate::migration::Prompt;

use super::script_project::ProjectScript;
pub(crate) use game::ExportGame;
pub(crate) use project::{PreparedProject, write_command};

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
    let interactive = args.format == OutputFormat::Human
        && io::stdin().is_terminal()
        && io::stderr().is_terminal();
    let mut stdin = interactive.then(|| io::stdin().lock());
    let mut input = stdin.as_mut().map(|stdin| stdin as &mut dyn BufRead);
    let target = match args.to {
        Some(target) => target,
        None => {
            let stdin = input
                .as_deref_mut()
                .ok_or(ProjectExportError::MissingTarget)?;
            let Some(target) = choose_target(stdin, stderr, messages)? else {
                writeln!(
                    stderr,
                    "{}",
                    messages.text(MsgId::CliImportGuideNothingWritten)
                )?;
                return Ok(());
            };
            target
        }
    };
    if let Some(family) = target.family() {
        return project::run(args, target, family, input, stderr, messages);
    }

    let contents = render_script(args, messages, |diagnostics| {
        report_diagnostics(stderr, messages, diagnostics.iter()).map(|_| ())
    })?;
    if let Some(output) = &args.output {
        write_staged(output, &contents)?;
        writeln!(
            stderr,
            "{}",
            messages.format(MsgId::CliExportWritten, [("output", display_path(output))])
        )?;
    } else {
        stdout.write_all(contents.as_bytes())?;
    }
    Ok(())
}

fn choose_target(
    stdin: &mut dyn BufRead,
    stderr: &mut dyn Write,
    messages: &Messages,
) -> Result<Option<ExportTarget>, CliError> {
    let targets = ExportTarget::value_variants();
    let names = targets
        .iter()
        .map(|target| target.name())
        .collect::<Vec<_>>();
    let mut prompt = Prompt::new(stdin, stderr, messages);
    prompt.list(&names)?;
    let choice = prompt.choose(&messages.text(MsgId::CliExportGuideTarget), &names, 0)?;
    Ok(choice.map(|index| targets[index]))
}

impl ExportTarget {
    pub(crate) const fn family(self) -> Option<ExportFamily> {
        match self {
            Self::Script => None,
            Self::Ink => Some(ExportFamily::Ink),
            Self::Json => Some(ExportFamily::Json),
            Self::Twee => Some(ExportFamily::Twee),
            Self::Yarn => Some(ExportFamily::Yarn),
        }
    }

    pub(crate) fn name(self) -> String {
        self.to_possible_value()
            .map_or_else(String::new, |value| value.get_name().to_owned())
    }
}

pub(crate) fn render_script(
    args: &ExportArgs,
    messages: &Messages,
    diagnostics: impl FnMut(&[Diagnostic]) -> Result<(), CliError>,
) -> Result<String, CliError> {
    let refused = [
        (
            args.accept_partial,
            "--accept-partial",
            "ink, json, twee or yarn",
        ),
        (args.game.is_some(), "--game", project::GAME_TARGETS),
    ];
    if let Some((_, option, target)) = refused.into_iter().find(|(is_given, ..)| *is_given) {
        return Err(ProjectExportError::Option { option, target }.into());
    }
    let medium = args.output.as_deref().map(Medium::of).transpose()?;
    let project = ProjectScript::load_reporting(&args.selection, diagnostics)?;
    let document = rows::document(&project, messages);
    Ok(match medium.unwrap_or(Medium::Markdown) {
        Medium::Markdown => markdown::render(&document),
        Medium::Html => html::render(&document),
    })
}
