use std::path::Path;

use recite_core::compiled::{CompiledAssetDecodeError, CompiledAssetEncodeError, FlatAssetError};

use crate::error::CliError;
use crate::fs::display_path;
use crate::i18n::{Messages, MsgId};

#[derive(Debug)]
pub(crate) enum UpgradeRefusal {
    Flat(FlatAssetError),
    Legacy(CompiledAssetDecodeError),
    Identity(CompiledAssetEncodeError),
    IdentityMismatch,
    NotRegular,
    TooLarge,
    Changed,
    OutputConflict,
}

impl UpgradeRefusal {
    pub(super) fn at(self, path: &Path) -> CliError {
        CliError::AssetUpgrade {
            path: path.to_owned(),
            refusal: self,
        }
    }

    pub(crate) fn message(&self, path: &Path, messages: &Messages) -> String {
        let path = display_path(path);
        let key = match self {
            Self::TooLarge | Self::Flat(FlatAssetError::AssetTooLarge) => {
                MsgId::CliAssetUpgradeSize
            }
            Self::NotRegular => MsgId::CliAssetUpgradeNotRegular,
            Self::Changed => MsgId::CliAssetUpgradeChanged,
            Self::OutputConflict => MsgId::CliAssetUpgradeConflict,
            Self::IdentityMismatch => MsgId::CliAssetUpgradeIdentityMismatch,
            Self::Flat(FlatAssetError::UnsupportedFormat) => MsgId::CliAssetUpgradeUnsupported,
            Self::Flat(FlatAssetError::ExpansionLimit { limit }) => {
                return messages.format(
                    MsgId::CliAssetUpgradeExpansion,
                    [("path", path), ("limit", limit.to_string())],
                );
            }
            Self::Flat(error) => {
                return messages.format(
                    MsgId::CliAssetUpgradeFlat,
                    [("path", path), ("reason", error.to_string())],
                );
            }
            Self::Legacy(error) => {
                return messages.format(
                    MsgId::CliAssetUpgradeLegacy,
                    [("path", path), ("reason", error.to_string())],
                );
            }
            Self::Identity(error) => {
                return messages.format(
                    MsgId::CliAssetUpgradeIdentity,
                    [("path", path), ("reason", error.to_string())],
                );
            }
        };
        messages.format(key, [("path", path)])
    }
}
