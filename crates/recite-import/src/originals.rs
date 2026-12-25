//! What the source tool called each block, line and choice that has another name in Recite.
use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::{ImportReport, SourceFamily};

const FORMAT_VERSION: u32 = 1;

/// The names an import changed, so the dialogue can go back to its tool under the names it had.
/// A name that isn't here is the same in both.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct OriginalNames {
    family: SourceFamily,
    blocks: BTreeMap<String, String>,
    ids: BTreeMap<String, String>,
}

#[derive(Debug, thiserror::Error)]
#[non_exhaustive]
pub enum OriginalNamesError {
    #[error(transparent)]
    Toml(#[from] toml::de::Error),
    #[error("unsupported format_version {0}; expected {FORMAT_VERSION}")]
    FormatVersion(u32),
}

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct Wire {
    format_version: u32,
    from: SourceFamily,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    blocks: BTreeMap<String, String>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    ids: BTreeMap<String, String>,
}

impl OriginalNames {
    /// What the file is called, at the root of an imported project.
    pub const FILE_NAME: &str = "original-names.toml";

    pub fn parse(source: &str) -> Result<Self, OriginalNamesError> {
        let wire: Wire = toml::from_str(source)?;
        if wire.format_version != FORMAT_VERSION {
            return Err(OriginalNamesError::FormatVersion(wire.format_version));
        }
        Ok(Self {
            family: wire.from,
            blocks: wire.blocks,
            ids: wire.ids,
        })
    }

    /// Sorted by the name in Recite.
    #[must_use]
    pub fn to_toml_string(&self) -> String {
        toml::to_string(&Wire {
            format_version: FORMAT_VERSION,
            from: self.family,
            blocks: self.blocks.clone(),
            ids: self.ids.clone(),
        })
        .unwrap_or_else(|error| unreachable!("tables of strings always serialize: {error}"))
    }

    /// The tool the names belong to.
    #[must_use]
    pub const fn family(&self) -> SourceFamily {
        self.family
    }

    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.blocks.is_empty() && self.ids.is_empty()
    }

    #[must_use]
    pub fn block<'a>(&'a self, name: &'a str) -> &'a str {
        self.blocks.get(name).map_or(name, String::as_str)
    }

    /// The original ID of a line or choice.
    #[must_use]
    pub fn id<'a>(&'a self, id: &'a str) -> &'a str {
        self.ids.get(id).map_or(id, String::as_str)
    }
}

impl From<&ImportReport> for OriginalNames {
    fn from(report: &ImportReport) -> Self {
        let mut names = Self {
            family: report.family,
            blocks: BTreeMap::new(),
            ids: BTreeMap::new(),
        };
        for mapping in report.files.iter().flat_map(|file| &file.mappings) {
            let Some(original) = &mapping.original_id else {
                continue;
            };
            if *original == mapping.generated_id {
                continue;
            }
            let changed = if mapping.construct == "block" {
                &mut names.blocks
            } else {
                &mut names.ids
            };
            changed.insert(mapping.generated_id.clone(), original.clone());
        }
        names
    }
}
