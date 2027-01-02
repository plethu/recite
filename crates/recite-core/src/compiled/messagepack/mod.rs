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
use wire::{MsgDialogue, MsgHeader};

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

/// The header of an encoded asset, and the bytes of the tables after it. A project writes the same
/// tables under every scene's header, so assets with equal tables hold the same dialogue. The
/// tables aren't checked.
pub fn split_compiled_dialogue_messagepack(
    bytes: &[u8],
) -> Result<(CompiledAssetHeader, &[u8]), CompiledAssetDecodeError> {
    check_encoded_format(bytes)?;
    let (_, start) = messagepack_array_len(bytes)
        .ok_or_else(|| malformed("the asset isn't a MessagePack array".to_owned()))?;
    let mut rest = &bytes[start..];
    let header = MsgHeader::deserialize(&mut rmp_serde::Deserializer::new(&mut rest))
        .map_err(|error| malformed(error.to_string()))?;
    Ok((header.try_into()?, rest))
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
/// This is the sole encoder authority for compiled dialogue bytes. The
/// compiler delegates here, and callers may use the exact bytes for durable
/// content identity without introducing a second semantic serialization.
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

/// The canonical bytes of `dialogue` under each of `headers`, each what
/// [`encode_compiled_dialogue_messagepack`] gives the dialogue with that header. A project writes
/// the same tables under every scene's header, so they are validated and encoded once.
pub fn encode_compiled_dialogue_messagepack_under(
    dialogue: &CompiledDialogue,
    headers: &[CompiledAssetHeader],
) -> Result<Vec<Vec<u8>>, CompiledAssetEncodeError> {
    let encoded = encode_compiled_dialogue_messagepack(dialogue)?;
    let tables = encoded
        .strip_prefix(encode::serialize_prefix(&dialogue.header)?.as_slice())
        .ok_or_else(|| {
            CompiledAssetEncodeError::MessagePack(
                "the encoded header is not where the tables begin".to_owned(),
            )
        })?;
    headers
        .iter()
        .map(|header| {
            check_format(header)?;
            let mut bytes = encode::serialize_prefix(header)?;
            bytes.extend_from_slice(tables);
            Ok(bytes)
        })
        .collect()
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

fn check_format(header: &CompiledAssetHeader) -> Result<(), CompiledAssetEncodeError> {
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
