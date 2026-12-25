use std::path::PathBuf;

use crate::fs::display_path;
use crate::i18n::{Messages, MsgId};

/// Why `recite export` couldn't write a project for another tool.
#[derive(Debug)]
pub(crate) enum ProjectExportError {
    /// An option that only another `--format` takes.
    Option {
        option: &'static str,
        format: &'static str,
    },
    /// The record of the names an import changed can't be read.
    OriginalNames {
        path: PathBuf,
        source: recite_import::OriginalNamesError,
    },
    Convert(recite_import::ExportError),
}

impl std::fmt::Display for ProjectExportError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Option { option, format } => {
                write!(formatter, "{option} only works with --format {format}")
            }
            Self::OriginalNames { path, source } => {
                write!(formatter, "{}: {source}", display_path(path))
            }
            Self::Convert(error) => error.fmt(formatter),
        }
    }
}

impl ProjectExportError {
    pub(crate) fn to_user_message(&self, messages: &Messages) -> String {
        match self {
            Self::Option { option, format } => messages.format(
                MsgId::CliErrorExportOption,
                [
                    ("option", (*option).to_owned()),
                    ("format", (*format).to_owned()),
                ],
            ),
            Self::OriginalNames { .. } | Self::Convert(_) => {
                messages.format(MsgId::CliErrorGeneric, [("message", self.to_string())])
            }
        }
    }
}
