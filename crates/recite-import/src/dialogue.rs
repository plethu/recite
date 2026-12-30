//! A whole project as one JSON document, which an export writes and an import reads.
//! `schemas/recite-dialogue-v1.schema.json` describes it.
mod check;
mod compare;
mod findings;
pub(crate) mod read;
pub(crate) mod source;
pub(crate) mod statements;
pub(crate) mod values;
pub(crate) mod visit;

use std::borrow::Cow;
use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::{OriginalNames, OriginalNamesError, Provenance};
use statements::Statement;
use values::Metadata;

pub(crate) const FORMAT: &str = "recite-dialogue";
pub(crate) const FORMAT_VERSION: u32 = 1;

#[derive(Deserialize, Serialize)]
pub(crate) struct Document<'a> {
    pub(crate) format: Cow<'a, str>,
    pub(crate) format_version: u32,
    pub(crate) name: Cow<'a, str>,
    pub(crate) language: Cow<'a, str>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub(crate) scenes: Vec<Scene<'a>>,
    pub(crate) files: Vec<File<'a>>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub(crate) translations: Vec<Translations<'a>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) schema: Option<Value>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) original_names: Option<Cow<'a, OriginalNames>>,
}

impl Document<'_> {
    pub(crate) fn validate_original_names(&self) -> Result<(), OriginalNamesError> {
        let Some(originals) = self.original_names.as_deref() else {
            return Ok(());
        };
        let blocks = || self.files.iter().flat_map(|file| &file.blocks);
        let mut ids = BTreeSet::new();
        for block in blocks() {
            statements::visit_ids(&block.statements, &mut |id| {
                ids.insert(id);
            });
        }
        originals.validate(blocks().map(|block| block.id.as_ref()).collect(), ids)
    }
}

#[derive(Deserialize, Serialize)]
pub(crate) struct Scene<'a> {
    pub(crate) id: Cow<'a, str>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) title: Option<Cow<'a, str>>,
    pub(crate) block: Cow<'a, str>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub(crate) participants: Vec<Cow<'a, str>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) presentation: Option<Cow<'a, str>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) cinematic_scene: Option<Cow<'a, str>>,
}

#[derive(Deserialize, Serialize)]
pub(crate) struct File<'a> {
    pub(crate) path: Cow<'a, str>,
    /// The comments before its first block.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub(crate) comments: Vec<Cow<'a, str>>,
    pub(crate) blocks: Vec<BlockRecord<'a>>,
}

#[derive(Deserialize, Serialize)]
pub(crate) struct BlockRecord<'a> {
    pub(crate) id: Cow<'a, str>,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub(crate) default: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) speaker: Option<Cow<'a, str>>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub(crate) metadata: Metadata<'a>,
    pub(crate) statements: Vec<Statement<'a>>,
    #[serde(skip)]
    pub(crate) origin: Origin,
}

/// Where a block, line or choice was in the import.
#[derive(Default)]
pub(crate) enum Origin {
    /// In a JSON document, at the same place.
    #[default]
    Document,
    Text {
        provenance: Provenance,
        original_id: Option<String>,
    },
    /// Nowhere: the import needed it.
    Added,
}

/// One catalogue. The first with a translation decides it.
#[derive(Deserialize, Serialize)]
pub(crate) struct Translations<'a> {
    pub(crate) language: Cow<'a, str>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) plural_forms: Option<Cow<'a, str>>,
    /// By PO context, which for lines and choices is the ID.
    pub(crate) texts: BTreeMap<Cow<'a, str>, Vec<Cow<'a, str>>>,
}
