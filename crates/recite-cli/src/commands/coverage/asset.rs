//! One compiled dialogue for all the scenes whose assets hold it.

use std::path::{Path, PathBuf};

use recite_build::AssetError;
use recite_core::compiled::{CompiledDialogue, ContentFingerprint, FlatDialogue};

use crate::error::CliError;

pub(super) struct SharedAsset {
    path: PathBuf,
    fingerprint: ContentFingerprint,
    dialogue: CompiledDialogue,
}

impl SharedAsset {
    pub(super) fn load(path: &Path) -> Result<Self, CliError> {
        let bytes = std::fs::read(path).map_err(|source| AssetError::Read {
            path: path.to_owned(),
            source,
        })?;
        let decode = |source| AssetError::Decode {
            path: path.to_owned(),
            source,
        };
        let asset = FlatDialogue::read(&bytes).map_err(decode)?;
        let fingerprint = asset.fingerprint_ignoring_asset_ids().map_err(decode)?;
        let dialogue = asset.materialize_dialogue().map_err(decode)?;
        Ok(Self {
            path: path.to_owned(),
            fingerprint,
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
        FlatDialogue::read(bytes)
            .and_then(|asset| asset.fingerprint_ignoring_asset_ids())
            .is_ok_and(|fingerprint| fingerprint == self.fingerprint)
    }
}

#[cfg(test)]
mod tests;
