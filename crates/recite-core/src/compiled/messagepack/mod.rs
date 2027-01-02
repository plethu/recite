use std::fmt;
use std::io::Cursor;

use serde::Deserialize;

use crate::CoreValueError;

use super::{
    COMPILED_ASSET_FORMAT_VERSION_V0, COMPILER_COMPATIBILITY_VERSION_V0, CompiledAssetHeader,
    CompiledDialogue, CompiledValueError,
};

pub(super) use probe::messagepack_asset_format_versions;
use validate::{ValidationMode, validate_dialogue};
use wire::MsgDialogue;

/// Error returned when encoding a compiled dialogue into canonical v0 bytes.
#[non_exhaustive]
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum CompiledAssetEncodeError {
    UnsupportedFormat {
        format_version: u16,
        compiler_compatibility_version: u16,
    },
    InvalidDialogue(String),
    MessagePack(String),
}

impl fmt::Display for CompiledAssetEncodeError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::UnsupportedFormat {
                format_version,
                compiler_compatibility_version,
            } => write!(
                formatter,
                "unsupported compiled asset format {format_version} with compatibility version {compiler_compatibility_version}"
            ),
            Self::InvalidDialogue(reason) => {
                write!(formatter, "invalid compiled dialogue: {reason}")
            }
            Self::MessagePack(reason) => {
                write!(formatter, "failed to encode MessagePack: {reason}")
            }
        }
    }
}

impl std::error::Error for CompiledAssetEncodeError {}

/// Error returned when decoding public v0 compiled dialogue asset bytes.
#[derive(Clone, Debug, Eq, PartialEq)]
#[non_exhaustive]
pub enum CompiledAssetDecodeError {
    UnsupportedFormat {
        format_version: u16,
        compiler_compatibility_version: u16,
    },
    MalformedAsset(String),
}

impl fmt::Display for CompiledAssetDecodeError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::UnsupportedFormat {
                format_version,
                compiler_compatibility_version,
            } => write!(
                formatter,
                "unsupported compiled asset format {format_version} with compatibility version {compiler_compatibility_version}"
            ),
            Self::MalformedAsset(reason) => write!(formatter, "malformed compiled asset: {reason}"),
        }
    }
}

impl std::error::Error for CompiledAssetDecodeError {}

/// Decode deterministic v0 `.recitec` MessagePack bytes into a compiled dialogue asset.
pub fn decode_compiled_dialogue_messagepack(
    bytes: &[u8],
) -> Result<CompiledDialogue, CompiledAssetDecodeError> {
    check_encoded_format(bytes)?;

    let mut cursor = Cursor::new(bytes);
    let mut deserializer = rmp_serde::Deserializer::new(&mut cursor);
    // Tuple tags and child arrays add transport levels to logical condition depth.
    deserializer.set_max_depth(super::MAX_COMPILED_CONDITION_DEPTH * 4 + 32);
    let wire = MsgDialogue::deserialize(&mut deserializer)
        .map_err(|error| malformed(error.to_string()))?;
    let consumed = usize::try_from(cursor.position())
        .map_err(|_| malformed("MessagePack cursor passed the asset's end".to_owned()))?;
    if consumed != bytes.len() {
        return Err(malformed(format!(
            "MessagePack asset has {} trailing bytes",
            bytes.len() - consumed
        )));
    }

    let dialogue = wire.try_into()?;
    validate_dialogue(&dialogue, ValidationMode::Decoded)?;
    dialogue
        .prime_content_fingerprint()
        .map_err(|error| malformed(error.to_string()))?;
    Ok(dialogue)
}

fn check_encoded_format(bytes: &[u8]) -> Result<(), CompiledAssetDecodeError> {
    match messagepack_asset_format_versions(bytes) {
        Some((format_version, compiler_compatibility_version))
            if format_version != COMPILED_ASSET_FORMAT_VERSION_V0
                || compiler_compatibility_version != COMPILER_COMPATIBILITY_VERSION_V0 =>
        {
            Err(CompiledAssetDecodeError::UnsupportedFormat {
                format_version,
                compiler_compatibility_version,
            })
        }
        _ => Ok(()),
    }
}

/// Encode a compiled dialogue using the canonical v0 wire contract.
///
/// These bytes define canonical logical identity. Runtime assets use
/// [`super::encode_compiled_dialogue`].
pub fn encode_compiled_dialogue_messagepack(
    dialogue: &CompiledDialogue,
) -> Result<Vec<u8>, CompiledAssetEncodeError> {
    let result = encode_compiled_dialogue_messagepack_uncached(dialogue);
    match result {
        Ok(bytes) => {
            dialogue.cache_canonical_bytes(&bytes);
            Ok(bytes)
        }
        Err(error) => {
            dialogue.cache_content_fingerprint(Err(error.clone()));
            Err(error)
        }
    }
}

pub(in crate::compiled) fn encode_compiled_dialogue_messagepack_uncached(
    dialogue: &CompiledDialogue,
) -> Result<Vec<u8>, CompiledAssetEncodeError> {
    validate_compiled_dialogue(dialogue)?;
    encode::serialize_messagepack(dialogue)
}

pub(in crate::compiled) fn write_compiled_dialogue_messagepack(
    dialogue: &CompiledDialogue,
    writer: &mut impl std::io::Write,
) -> Result<(), CompiledAssetEncodeError> {
    validate_compiled_dialogue(dialogue)?;
    encode::write_messagepack(dialogue, writer)
}

/// Validate the complete canonical payload without serializing or fingerprinting.
/// Encoding delegates to this same header and semantic validation authority.
pub fn validate_compiled_dialogue(
    dialogue: &CompiledDialogue,
) -> Result<(), CompiledAssetEncodeError> {
    check_format(&dialogue.header)?;
    validate_dialogue(dialogue, ValidationMode::Canonical).map_err(CompiledAssetEncodeError::from)
}

pub(super) fn check_format(header: &CompiledAssetHeader) -> Result<(), CompiledAssetEncodeError> {
    if header.format_version != COMPILED_ASSET_FORMAT_VERSION_V0
        || header.compiler_compatibility_version != COMPILER_COMPATIBILITY_VERSION_V0
    {
        return Err(CompiledAssetEncodeError::UnsupportedFormat {
            format_version: header.format_version,
            compiler_compatibility_version: header.compiler_compatibility_version,
        });
    }
    Ok(())
}

pub(super) mod encode;
mod interpolation;
mod probe;
mod tags;
mod validate;
mod wire;

pub use probe::{messagepack_array_len, messagepack_u16};

fn malformed(reason: String) -> CompiledAssetDecodeError {
    CompiledAssetDecodeError::MalformedAsset(reason)
}

impl From<CompiledValueError> for CompiledAssetDecodeError {
    fn from(error: CompiledValueError) -> Self {
        malformed(error.to_string())
    }
}

impl From<CompiledAssetDecodeError> for CompiledAssetEncodeError {
    fn from(error: CompiledAssetDecodeError) -> Self {
        match error {
            CompiledAssetDecodeError::UnsupportedFormat {
                format_version,
                compiler_compatibility_version,
            } => Self::UnsupportedFormat {
                format_version,
                compiler_compatibility_version,
            },
            CompiledAssetDecodeError::MalformedAsset(reason) => Self::InvalidDialogue(reason),
        }
    }
}

impl From<CoreValueError> for CompiledAssetDecodeError {
    fn from(error: CoreValueError) -> Self {
        malformed(error.to_string())
    }
}
