use std::path::PathBuf;

use crate::fs::display_path;
use crate::i18n::{Messages, MsgId};
use crate::migration::Family;

/// Input files `recite import` refuses before reading any of them as dialogue.
#[derive(Debug, Clone, Eq, PartialEq)]
pub(crate) enum ImportInputError {
    /// No inputs were named, and there is no terminal to ask in.
    NoInputs,
    /// `--from` was left out and the extension doesn't name a format.
    FormatUnknown { path: PathBuf },
    /// `--from` was left out and the extensions name different formats.
    FormatsMixed { first: PathBuf, second: PathBuf },
    /// Source IDs and project paths are text, so every input path must be valid UTF-8.
    NonUtf8Path { path: PathBuf },
    /// The same file was given twice.
    Repeated { path: PathBuf },
    /// Two inputs differ only in extension, so both would be written to one project path.
    SameDestination {
        first: PathBuf,
        second: PathBuf,
        recite_path: String,
    },
    /// `--from` was left out, and a folder has stories from more than one tool.
    StoriesMixed {
        path: PathBuf,
        first: Family,
        second: Family,
    },
    /// A folder has more than one project.
    SeparateProjects { first: PathBuf, second: PathBuf },
    /// A folder or project has no dialogue in it that Recite imports.
    NoStory { path: PathBuf },
    /// A Yarn Spinner project that can't be read.
    YarnProject { path: PathBuf, problem: String },
    /// `--check` was given files from a tool whose imports leave no comments.
    CheckUnsupported,
}

impl std::fmt::Display for ImportInputError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::NoInputs => formatter.write_str("no files to import"),
            Self::CheckUnsupported => {
                formatter.write_str("--check only compares .ink, .twee and .yarn files")
            }
            Self::StoriesMixed {
                path,
                first,
                second,
            } => write!(
                formatter,
                "{} contains stories from both {} and {}",
                display_path(path),
                first.tool(),
                second.tool()
            ),
            Self::SeparateProjects { first, second } => write!(
                formatter,
                "{} and {} are separate projects",
                display_path(first),
                display_path(second)
            ),
            Self::NoStory { path } => {
                write!(
                    formatter,
                    "{} has no dialogue to import",
                    display_path(path)
                )
            }
            Self::YarnProject { path, problem } => {
                write!(formatter, "can't read {}: {problem}", display_path(path))
            }
            Self::FormatUnknown { path } => write!(
                formatter,
                "can't tell which tool {} was written for",
                display_path(path)
            ),
            Self::FormatsMixed { first, second } => write!(
                formatter,
                "{} and {} were written for different tools",
                display_path(first),
                display_path(second)
            ),
            Self::NonUtf8Path { path } => {
                write!(formatter, "{} is not a UTF-8 path", path.display())
            }
            Self::Repeated { path } => {
                write!(formatter, "{} is given more than once", display_path(path))
            }
            Self::SameDestination {
                first,
                second,
                recite_path,
            } => write!(
                formatter,
                "{} and {} would both become {recite_path}",
                display_path(first),
                display_path(second)
            ),
        }
    }
}

impl ImportInputError {
    pub(crate) fn to_user_message(&self, messages: &Messages) -> String {
        match self {
            Self::NoInputs => messages.text(MsgId::CliErrorImportNoInputs),
            Self::CheckUnsupported => messages.text(MsgId::CliErrorImportCheckUnsupported),
            Self::StoriesMixed {
                path,
                first,
                second,
            } => messages.format(
                MsgId::CliErrorImportStoriesMixed,
                [
                    ("path", display_path(path)),
                    ("first", first.tool().to_owned()),
                    ("second", second.tool().to_owned()),
                ],
            ),
            Self::SeparateProjects { first, second } => messages.format(
                MsgId::CliErrorImportSeparateProjects,
                [
                    ("first", display_path(first)),
                    ("second", display_path(second)),
                ],
            ),
            Self::NoStory { path } => {
                messages.format(MsgId::CliErrorImportNoStory, [("path", display_path(path))])
            }
            Self::YarnProject { path, problem } => messages.format(
                MsgId::CliErrorImportYarnProject,
                [("path", display_path(path)), ("problem", problem.clone())],
            ),
            Self::FormatUnknown { path } => messages.format(
                MsgId::CliErrorImportFormatUnknown,
                [("path", display_path(path))],
            ),
            Self::FormatsMixed { first, second } => messages.format(
                MsgId::CliErrorImportFormatsMixed,
                [
                    ("first", display_path(first)),
                    ("second", display_path(second)),
                ],
            ),
            Self::NonUtf8Path { path } => messages.format(
                MsgId::CliErrorImportNonUtf8Path,
                [("path", path.display().to_string())],
            ),
            Self::Repeated { path } => messages.format(
                MsgId::CliErrorImportRepeated,
                [("path", display_path(path))],
            ),
            Self::SameDestination {
                first,
                second,
                recite_path,
            } => messages.format(
                MsgId::CliErrorImportSameDestination,
                [
                    ("first", display_path(first)),
                    ("second", display_path(second)),
                    ("destination", recite_path.clone()),
                ],
            ),
        }
    }
}
