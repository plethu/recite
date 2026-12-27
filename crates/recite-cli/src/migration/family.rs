//! The tools `recite import` reads from, and how a file's extension names one.
use std::path::{Path, PathBuf};

use clap::ValueEnum;
use recite_import::SourceFamily;

use crate::error::ImportInputError;

#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd, ValueEnum)]
pub(crate) enum Family {
    Json,
    Csv,
    Twee,
    Ink,
    Yarn,
}

impl Family {
    /// The format a file's extension names, ignoring case.
    pub(crate) fn of_path(path: &Path) -> Option<Self> {
        let extension = path.extension()?.to_str()?.to_ascii_lowercase();
        match extension.as_str() {
            "json" => Some(Self::Json),
            "csv" => Some(Self::Csv),
            "twee" | "tw" => Some(Self::Twee),
            "ink" => Some(Self::Ink),
            "yarn" => Some(Self::Yarn),
            _ => None,
        }
    }

    /// `--from` when given, otherwise the one format every input's extension names.
    pub(crate) fn resolve(from: Option<Self>, paths: &[PathBuf]) -> Result<Self, ImportInputError> {
        if let Some(family) = from {
            return Ok(family);
        }
        let mut named: Option<(Self, &PathBuf)> = None;
        for path in paths {
            let family = Self::of_path(path)
                .ok_or_else(|| ImportInputError::FormatUnknown { path: path.clone() })?;
            match named {
                None => named = Some((family, path)),
                Some((first_family, first)) if first_family != family => {
                    return Err(ImportInputError::FormatsMixed {
                        first: first.clone(),
                        second: path.clone(),
                    });
                }
                Some(_) => {}
            }
        }
        named
            .map(|(family, _)| family)
            .ok_or(ImportInputError::NoInputs)
    }

    /// The tool's own name, which stays the same in every language.
    pub(crate) const fn tool(self) -> &'static str {
        match self {
            Self::Json => "JSON",
            Self::Csv => "CSV",
            Self::Twee => "Twee",
            Self::Ink => "Ink",
            Self::Yarn => "Yarn Spinner",
        }
    }

    /// Whether an import from this tool leaves what it can't convert as comments.
    pub(crate) const fn leaves_comments(self) -> bool {
        matches!(self, Self::Ink | Self::Yarn)
    }

    pub(crate) const fn has_records(self) -> bool {
        matches!(self, Self::Json | Self::Csv)
    }
}

impl From<Family> for SourceFamily {
    fn from(value: Family) -> Self {
        match value {
            Family::Json => Self::Json,
            Family::Csv => Self::Csv,
            Family::Twee => Self::Twee,
            Family::Ink => Self::Ink,
            Family::Yarn => Self::Yarn,
        }
    }
}

#[cfg(test)]
mod tests;
