use crate::compiled::{
    BlockIndex, COMPILED_ASSET_FORMAT_VERSION_V0, COMPILER_COMPATIBILITY_VERSION_V0,
    CompiledAssetEncodeError, CompiledAssetHeader, CompiledDialogue, ContentFingerprint,
    DialogueRef, LineIndex, SourceDigest, SourceFileIndex, V0_COMPILED_DIALOGUE_FIELDS,
    messagepack::messagepack_asset_format_versions, messagepack_array_len,
    validate_compiled_dialogue,
};

use super::{
    EnvelopeError, MAGIC, materialize,
    scene::{self, Scene, SceneError},
    scene_header::CompiledAssetHeaderView,
};

/// A failure at the flat compiled asset boundary.
#[derive(Debug, thiserror::Error, Eq, PartialEq)]
#[non_exhaustive]
pub enum FlatAssetError {
    #[error(
        "legacy MessagePack asset; run `recite upgrade` from its project or folder, or `recite upgrade FILE.recitec` for this file"
    )]
    LegacyMessagePack,
    #[error(
        "unsupported compiled asset format; use a compatible Recite build or upgrade the asset"
    )]
    UnsupportedFormat,
    #[error("unsupported compiled asset format version {0}; use a compatible Recite build")]
    UnsupportedEnvelopeVersion(u32),
    #[error(
        "unsupported compiled asset logical version {format} or compiler compatibility version {compatibility}; use a compatible Recite build"
    )]
    UnsupportedLogicalVersion { format: u32, compatibility: u32 },
    #[error("corrupt flat compiled asset ({0})")]
    CorruptFlat(String),
    #[error("canonical string expansion exceeds the {limit}-byte limit")]
    ExpansionLimit { limit: usize },
    #[error(
        "compiled asset exceeds the flat format's 32-bit size limit. Split the source project into smaller assets before compiling"
    )]
    AssetTooLarge,
    #[error("cannot encode flat compiled asset ({0})")]
    Encoding(String),
    #[error(transparent)]
    InvalidDialogue(#[from] CompiledAssetEncodeError),
    #[error("cannot allocate materialized compiled asset tables")]
    MaterializeAllocation,
}

impl FlatAssetError {
    pub(super) fn corrupt(reason: impl std::fmt::Debug) -> Self {
        Self::CorruptFlat(format!("{reason:?}"))
    }
}

/// Encode a validated dialogue in the current flat compiled asset format.
///
/// Table byte lengths and file offsets must fit in 32 bits. A smaller legacy
/// file can exceed this limit when its values become fixed-width rows.
pub fn encode_compiled_dialogue(dialogue: &CompiledDialogue) -> Result<Vec<u8>, FlatAssetError> {
    validate_compiled_dialogue(dialogue)?;
    scene::encode(dialogue).map_err(encoding_error)
}

/// Encode the same dialogue under each header, in input order.
pub fn encode_compiled_dialogue_under(
    dialogue: &CompiledDialogue,
    headers: &[CompiledAssetHeader],
) -> Result<Vec<Vec<u8>>, FlatAssetError> {
    validate_compiled_dialogue(dialogue)?;
    for header in headers {
        super::super::messagepack::check_format(header)?;
    }
    scene::encode_under(dialogue, headers).map_err(encoding_error)
}

fn encoding_error(error: SceneError) -> FlatAssetError {
    match error {
        error if error.exceeds_wire_size() => FlatAssetError::AssetTooLarge,
        SceneError::ExpansionLimit { limit } => FlatAssetError::ExpansionLimit { limit },
        _ => FlatAssetError::Encoding(format!("{error:?}")),
    }
}

/// A validated compiled asset borrowing the original flat bytes.
pub struct FlatDialogue<'a> {
    pub(super) scene: Scene<'a>,
    identity: ContentFingerprint,
    pub(super) source_digest: SourceDigest,
}

impl std::fmt::Debug for FlatDialogue<'_> {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("FlatDialogue")
            .field("asset_id", &self.header().asset_id())
            .finish_non_exhaustive()
    }
}

impl<'a> FlatDialogue<'a> {
    /// Validate a flat asset and compute its canonical logical identity.
    pub fn read(bytes: &'a [u8]) -> Result<Self, FlatAssetError> {
        if !bytes.starts_with(MAGIC) && !MAGIC.starts_with(bytes) {
            let legacy = messagepack_array_len(bytes)
                .is_some_and(|(count, _)| count == u32::from(V0_COMPILED_DIALOGUE_FIELDS))
                && messagepack_asset_format_versions(bytes)
                    == Some((
                        COMPILED_ASSET_FORMAT_VERSION_V0,
                        COMPILER_COMPATIBILITY_VERSION_V0,
                    ));
            return Err(if legacy {
                FlatAssetError::LegacyMessagePack
            } else {
                FlatAssetError::UnsupportedFormat
            });
        }
        let scene = Scene::read(bytes).map_err(|error| match error {
            SceneError::Envelope(EnvelopeError::Version(version)) => {
                FlatAssetError::UnsupportedEnvelopeVersion(version)
            }
            SceneError::Header(super::scene_header::SceneHeaderError::Versions {
                format,
                compatibility,
            }) => FlatAssetError::UnsupportedLogicalVersion {
                format,
                compatibility,
            },
            SceneError::Envelope(EnvelopeError::Features) => FlatAssetError::UnsupportedFormat,
            SceneError::ExpansionSize | SceneError::Envelope(EnvelopeError::FileSize) => {
                FlatAssetError::AssetTooLarge
            }
            SceneError::ExpansionLimit { limit } => FlatAssetError::ExpansionLimit { limit },
            _ => FlatAssetError::corrupt(error),
        })?;
        let identity = scene.fingerprint()?;
        let sources = scene.source_map.sources();
        let source_digest = SourceDigest::from_rows((0..sources.len()).map(|index| {
            sources
                .get(SourceFileIndex::new(index))
                .ok_or_else(|| FlatAssetError::corrupt("source row"))
        }))?;
        Ok(Self {
            scene,
            identity,
            source_digest,
        })
    }

    /// Read logical header metadata directly from the asset.
    pub fn header(&self) -> &CompiledAssetHeaderView<'a> {
        &self.scene.header
    }

    /// The canonical logical identity used by saves.
    pub fn content_fingerprint(&self) -> &ContentFingerprint {
        &self.identity
    }

    /// Compare project scene payloads independently of the two IDs assigned at publication.
    pub fn fingerprint_ignoring_asset_ids(&self) -> Result<ContentFingerprint, FlatAssetError> {
        self.scene
            .fingerprint_ignoring_asset_ids()
            .map_err(Into::into)
    }

    /// Resolve a block identifier through the asset's sorted lookup table.
    pub fn block_index(&self, id: &str) -> Option<BlockIndex> {
        DialogueRef::from(self).block_index(id).ok().flatten()
    }

    /// Borrow a line's decoded source text by its table index.
    pub fn line_source_text(&self, index: LineIndex) -> Option<&'a str> {
        self.scene
            .text
            .line(index)
            .map(|line| line.interpolation.singular.decoded)
    }

    /// Explicitly reconstruct the owned dialogue and retain its verified identity.
    pub fn materialize_dialogue(&self) -> Result<CompiledDialogue, FlatAssetError> {
        let dialogue = CompiledDialogue::new(materialize::payload(self)?);
        dialogue.cache_content_fingerprint(Ok(self.identity.clone()));
        Ok(dialogue)
    }
}

#[cfg(test)]
mod tests;
