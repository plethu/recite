//! One compiled dialogue for all the scenes whose assets hold it.

use std::path::{Path, PathBuf};

use recite_build::AssetError;
use recite_core::compiled::{
    CompiledAssetHeader, CompiledDialogue, decode_compiled_dialogue_messagepack,
    split_compiled_dialogue_messagepack,
};

use crate::error::CliError;

pub(super) struct SharedAsset {
    path: PathBuf,
    bytes: Vec<u8>,
    dialogue: CompiledDialogue,
}

impl SharedAsset {
    pub(super) fn load(path: &Path) -> Result<Self, CliError> {
        let bytes = std::fs::read(path).map_err(|source| AssetError::Read {
            path: path.to_owned(),
            source,
        })?;
        let dialogue =
            decode_compiled_dialogue_messagepack(&bytes).map_err(|source| AssetError::Decode {
                path: path.to_owned(),
                source,
            })?;
        Ok(Self {
            path: path.to_owned(),
            bytes,
            dialogue,
        })
    }

    pub(super) fn dialogue(&self) -> &CompiledDialogue {
        &self.dialogue
    }

    /// Whether the asset at `path` differs only in its IDs. False when it can't be read, which
    /// loading it then reports.
    pub(super) fn matches(&self, path: &Path) -> bool {
        self.path == path || std::fs::read(path).is_ok_and(|bytes| self.differs_only_in_ids(&bytes))
    }

    fn differs_only_in_ids(&self, bytes: &[u8]) -> bool {
        let split = split_compiled_dialogue_messagepack;
        let (Ok((_, tables)), Ok((header, others))) = (split(&self.bytes), split(bytes)) else {
            return false;
        };
        tables == others && same_but_ids(&self.dialogue.header, header)
    }
}

fn same_but_ids(own: &CompiledAssetHeader, other: CompiledAssetHeader) -> bool {
    CompiledAssetHeader {
        asset_id: own.asset_id.clone(),
        source_map_id: own.source_map_id.clone(),
        ..other
    } == *own
}
