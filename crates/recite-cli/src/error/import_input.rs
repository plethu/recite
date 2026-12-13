use std::path::PathBuf;

use crate::fs::display_path;
use crate::i18n::{Messages, MsgId};

/// Input files `recite import` refuses before reading any of them as dialogue.
#[derive(Debug, Clone, Eq, PartialEq)]
pub(crate) enum ImportInputError {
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
}

impl std::fmt::Display for ImportInputError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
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
