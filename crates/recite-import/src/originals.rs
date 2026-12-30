//! What the source tool called each block, line and choice that has another name in Recite.
use std::collections::btree_map::Entry;
use std::collections::{BTreeMap, BTreeSet};

use serde::de::{self, MapAccess, Visitor};
use serde::{Deserialize, Deserializer, Serialize};

use crate::{ImportReport, SourceFamily};

const FORMAT_VERSION: u32 = 1;

/// The names an import changed, so the dialogue can go back to its tool under the names it had.
/// A name that isn't here is the same in both.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct OriginalNames {
    #[serde(rename = "from")]
    family: SourceFamily,
    #[serde(
        default,
        deserialize_with = "unique_names",
        skip_serializing_if = "BTreeMap::is_empty"
    )]
    blocks: BTreeMap<String, String>,
    #[serde(
        default,
        deserialize_with = "unique_names",
        skip_serializing_if = "BTreeMap::is_empty"
    )]
    ids: BTreeMap<String, String>,
}

#[derive(Debug, thiserror::Error)]
#[non_exhaustive]
pub enum OriginalNamesError {
    #[error(transparent)]
    Toml(#[from] toml::de::Error),
    #[error("unsupported format_version {0}; expected {FORMAT_VERSION}")]
    FormatVersion(u32),
    #[error("no {kind} in the project has the Recite name {name:?}")]
    Unknown { kind: &'static str, name: String },
    #[error("invalid original {kind} name {original:?} for {name:?}")]
    Invalid {
        kind: &'static str,
        name: String,
        original: String,
    },
    #[error("{kind} names {first:?} and {second:?} both restore to {original:?}")]
    Conflict {
        kind: &'static str,
        first: String,
        second: String,
        original: String,
    },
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

    pub(crate) fn validate(
        &self,
        blocks: BTreeSet<&str>,
        ids: BTreeSet<&str>,
    ) -> Result<(), OriginalNamesError> {
        validate_names("block", &self.blocks, blocks, |name| {
            self.family != SourceFamily::Yarn || crate::export::is_yarn_node_name(name)
        })?;
        validate_names("line or choice", &self.ids, ids, |name| {
            self.family != SourceFamily::Yarn || !name.contains(crate::yarn::ends_hashtag)
        })
    }
}

impl From<&ImportReport> for OriginalNames {
    fn from(report: &ImportReport) -> Self {
        if let Some(originals) = report
            .project
            .as_ref()
            .and_then(|project| project.original_names.as_ref())
        {
            return originals.clone();
        }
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

pub(super) fn restorable(original: &str) -> bool {
    !original.is_empty()
        && original.trim() == original
        && !original
            .chars()
            .any(|c| c.is_control() || matches!(c, '\u{2028}' | '\u{2029}'))
}

fn validate_names(
    kind: &'static str,
    mappings: &BTreeMap<String, String>,
    names: BTreeSet<&str>,
    accepted: impl Fn(&str) -> bool,
) -> Result<(), OriginalNamesError> {
    if mappings.is_empty() {
        return Ok(());
    }
    for (name, original) in mappings {
        if !names.contains(name.as_str()) {
            return Err(OriginalNamesError::Unknown {
                kind,
                name: name.clone(),
            });
        }
        if !restorable(original) || !accepted(original) {
            return Err(OriginalNamesError::Invalid {
                kind,
                name: name.clone(),
                original: original.clone(),
            });
        }
    }
    let mut used = BTreeMap::new();
    for name in names {
        let original = mappings.get(name).map_or(name, String::as_str);
        if let Some(first) = used.insert(original, name) {
            return Err(OriginalNamesError::Conflict {
                kind,
                first: first.to_owned(),
                second: name.to_owned(),
                original: original.to_owned(),
            });
        }
    }
    Ok(())
}

fn unique_names<'de, D>(deserializer: D) -> Result<BTreeMap<String, String>, D::Error>
where
    D: Deserializer<'de>,
{
    struct Names;

    impl<'de> Visitor<'de> for Names {
        type Value = BTreeMap<String, String>;

        fn expecting(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
            formatter.write_str("a map of Recite names to original names")
        }

        fn visit_map<M: MapAccess<'de>>(self, mut entries: M) -> Result<Self::Value, M::Error> {
            let mut names = BTreeMap::new();
            while let Some((name, original)) = entries.next_entry::<String, String>()? {
                match names.entry(name) {
                    Entry::Vacant(entry) => {
                        entry.insert(original);
                    }
                    Entry::Occupied(entry) => {
                        return Err(de::Error::custom(format_args!(
                            "duplicate original-name key {:?}",
                            entry.key()
                        )));
                    }
                }
            }
            Ok(names)
        }
    }

    deserializer.deserialize_map(Names)
}
