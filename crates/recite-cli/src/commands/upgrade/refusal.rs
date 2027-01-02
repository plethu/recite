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
    OutsideProject,
    TooLarge,
    Changed,
    OutputConflict,
    Protected,
    ProtectedText,
    #[cfg(windows)]
    NonUtf8Path,
    RollbackLink(std::io::Error),
    ReplacementIo(std::io::Error),
    #[cfg(not(target_os = "linux"))]
    Replacement(safe_text_file::Error),
}

impl UpgradeRefusal {
    pub(super) fn for_text(error: CliError) -> CliError {
        match error {
            CliError::AssetUpgrade {
                path,
                refusal: Self::Protected,
            } => Self::ProtectedText.at(&path),
            CliError::AssetUpgrade {
                path,
                refusal: Self::ReplacementIo(source),
            } => CliError::Write { path, source },
            #[cfg(not(target_os = "linux"))]
            CliError::AssetUpgrade {
                path,
                refusal: Self::Replacement(safe_text_file::Error::Io { source, .. }),
            } => CliError::Write { path, source },
            other => other,
        }
    }

    pub(in crate::commands) fn at(self, path: &Path) -> CliError {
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
            Self::OutsideProject => MsgId::CliAssetUpgradeOutsideProject,
            #[cfg(not(target_os = "linux"))]
            Self::Replacement(safe_text_file::Error::NotFile) => MsgId::CliAssetUpgradeNotRegular,
            Self::Protected => MsgId::CliAssetUpgradeProtected,
            Self::ProtectedText => MsgId::CliUpgradeProtectedText,
            #[cfg(windows)]
            Self::NonUtf8Path => MsgId::CliErrorImportNonUtf8Path,
            Self::RollbackLink(error) => {
                return messages.format(
                    MsgId::CliUpgradeRollbackLink,
                    [("path", path), ("reason", error.to_string())],
                );
            }
            #[cfg(not(target_os = "linux"))]
            Self::Replacement(safe_text_file::Error::Interrupted {
                original,
                new,
                source,
                ..
            }) => {
                let new = display_path(new);
                let reason = source.to_string();
                return if let Some(original) = original {
                    messages.format(
                        MsgId::CliAssetUpgradeInterrupted,
                        [
                            ("path", path),
                            ("original", display_path(original)),
                            ("new", new),
                            ("reason", reason),
                        ],
                    )
                } else {
                    messages.format(
                        MsgId::CliAssetUpgradeInterruptedMissing,
                        [("path", path), ("new", new), ("reason", reason)],
                    )
                };
            }
            Self::ReplacementIo(error) => {
                return messages.format(
                    MsgId::CliAssetUpgradeReplace,
                    [("path", path), ("reason", error.to_string())],
                );
            }
            #[cfg(not(target_os = "linux"))]
            Self::Replacement(error) => {
                let reason = match error {
                    safe_text_file::Error::Io { source, .. } => source.to_string(),
                    error => error.to_string(),
                };
                return messages.format(
                    MsgId::CliAssetUpgradeReplace,
                    [("path", path), ("reason", reason)],
                );
            }
            Self::Changed => MsgId::CliAssetUpgradeChanged,
            Self::OutputConflict => MsgId::CliAssetUpgradeConflict,
            Self::IdentityMismatch => MsgId::CliAssetUpgradeIdentityMismatch,
            Self::Flat(
                FlatAssetError::UnsupportedFormat
                | FlatAssetError::UnsupportedEnvelopeVersion(_)
                | FlatAssetError::UnsupportedLogicalVersion { .. },
            ) => MsgId::CliAssetUpgradeUnsupported,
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
