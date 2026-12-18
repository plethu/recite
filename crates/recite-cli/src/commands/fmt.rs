//! `fmt`: rewriting `.recite` files in the canonical layout.
//!
//! The parser's formatter decides the layout, as it does for the language server, with the
//! indentation each file's project asks for. A file with errors is reported and left alone, and
//! the rest are still formatted. Changed files are written together, so a run never leaves some
//! of them rewritten and others not.

use std::collections::{BTreeMap, BTreeSet};
use std::io::Write;
use std::path::{Path, PathBuf};

use recite_config::{ProjectDiscoveryError, discover_project};
use recite_core::{Diagnostic, Indent};
use recite_parser::{FormatError, format_source};
use recite_ui::UiArg;

use crate::args::FmtArgs;
use crate::diagnostics::{Subject, report_diagnostics, report_success};
use crate::error::CliError;
use crate::fs::{
    collect_input_files, display_path, paths_or_project_documents, write_staged_together,
};
use crate::i18n::{Messages, MsgId};

/// Whether `fmt` writes the formatted files or only reports which ones would change.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum FmtMode {
    Write,
    Check,
}

impl FmtMode {
    pub(crate) const fn of(args: &FmtArgs) -> Self {
        if args.check { Self::Check } else { Self::Write }
    }
}

pub(crate) struct FmtReport {
    pub(crate) mode: FmtMode,
    pub(crate) file_count: usize,
    /// Files not in the canonical layout: rewritten in [`FmtMode::Write`], left alone in
    /// [`FmtMode::Check`].
    pub(crate) changed: Vec<PathBuf>,
    /// Errors in files left alone, whose nesting can't be trusted.
    pub(crate) diagnostics: Vec<Diagnostic>,
}

pub(super) fn run(
    args: &FmtArgs,
    stderr: &mut dyn Write,
    messages: &Messages,
) -> Result<(), CliError> {
    let report = format_files(&args.paths, FmtMode::of(args))?;
    let message = match report.mode {
        FmtMode::Write => MsgId::CliFmtFormatted,
        FmtMode::Check => MsgId::CliFmtWouldFormat,
    };
    for path in &report.changed {
        let text = messages.format(message, [("path", display_path(path))]);
        writeln!(stderr, "{text}")?;
    }
    if !report.diagnostics.is_empty() {
        report_diagnostics(stderr, messages, report.diagnostics.iter())?;
        return Err(CliError::Diagnostics);
    }
    if report.mode == FmtMode::Check && !report.changed.is_empty() {
        let count = report.changed.len();
        let text = messages.format(MsgId::CliFmtUnformattedCheck, [("count", count)]);
        writeln!(stderr, "{text}")?;
        return Err(CliError::Diagnostics);
    }
    let summary = if report.changed.is_empty() {
        messages.format(
            MsgId::CliFmtAlreadyFormatted,
            [("count", report.file_count)],
        )
    } else {
        messages.format(
            MsgId::CliFmtSummary,
            [
                ("changed", UiArg::from(report.changed.len())),
                ("count", UiArg::from(report.file_count)),
            ],
        )
    };
    report_success(stderr, messages, Subject::Message(summary))
}

/// Formats the sources `paths` name, or the project's when there are none.
///
/// # Errors
///
/// [`CliError::FormatUnsafe`] before anything is written when the formatter refuses its own
/// output for any file, and the usual input and write errors.
pub(crate) fn format_files(paths: &[PathBuf], mode: FmtMode) -> Result<FmtReport, CliError> {
    let files = each_file_once(collect_input_files(&paths_or_project_documents(paths)?)?);
    let mut indents = BTreeMap::<PathBuf, Indent>::new();
    let mut changed = Vec::new();
    let mut diagnostics = Vec::new();
    for file in &files {
        let directory = file.parent().map_or_else(PathBuf::new, Path::to_path_buf);
        let indent = match indents.get(&directory) {
            Some(indent) => *indent,
            None => {
                let indent = project_indent(&directory)?;
                indents.insert(directory, indent);
                indent
            }
        };
        let source = std::fs::read_to_string(file).map_err(|source| CliError::Read {
            path: file.clone(),
            source,
        })?;
        match format_source(&display_path(file), &source, indent) {
            Ok(formatted) if formatted.is_unchanged() => {}
            Ok(formatted) => changed.push((file.clone(), formatted.text().to_owned())),
            Err(FormatError::Malformed(errors)) => diagnostics.extend(errors),
            // `Unsafe`, and any refusal added later: the formatter doesn't trust its output.
            Err(_) => return Err(CliError::FormatUnsafe { path: file.clone() }),
        }
    }
    if mode == FmtMode::Write {
        let writes: Vec<(&Path, &[u8])> = changed
            .iter()
            .map(|(path, text)| (path.as_path(), text.as_bytes()))
            .collect();
        write_staged_together(&writes)?;
    }
    Ok(FmtReport {
        mode,
        file_count: files.len(),
        changed: changed.into_iter().map(|(path, _)| path).collect(),
        diagnostics,
    })
}

/// The indentation the project around `directory` asks for, or the default outside a project.
fn project_indent(directory: &Path) -> Result<Indent, CliError> {
    let start = if directory.as_os_str().is_empty() {
        Path::new(".")
    } else {
        directory
    };
    match discover_project(start) {
        Ok(report) => Ok(report.manifest().source().manifest().format.indent),
        Err(ProjectDiscoveryError::NotFound { .. }) => Ok(Indent::default()),
        Err(source) => Err(CliError::ProjectDiscovery { source }),
    }
}

/// `files` with each file once however many paths reach it, preferring a path that isn't a
/// symlink, in path order.
fn each_file_once(mut files: Vec<PathBuf>) -> Vec<PathBuf> {
    files.sort_by_key(|file| file.is_symlink());
    let mut seen = BTreeSet::new();
    files.retain(|file| seen.insert(std::fs::canonicalize(file).unwrap_or_else(|_| file.clone())));
    files.sort();
    files
}
