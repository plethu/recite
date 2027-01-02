//! Offline import of the frozen MessagePack asset format.

use recite_core::compiled::{
    COMPILED_ASSET_FORMAT_VERSION_V0, COMPILER_COMPATIBILITY_VERSION_V0, CompiledAssetDecodeError,
    CompiledAssetEncodeError, CompiledDialogue, MAX_COMPILED_CONDITION_DEPTH,
    messagepack_array_len, messagepack_u16,
};
use serde::Deserialize;
use std::io::Cursor;
use wire::MsgDialogue;

mod interpolation;
mod tags;
mod wire;

#[cfg(test)]
mod tests;

use recite_core::compiled::{FlatDialogue, encode_compiled_dialogue};

use super::UpgradeRefusal;

pub(super) fn convert<T>(
    bytes: &[u8],
    inspect: impl FnOnce(&FlatDialogue<'_>) -> T,
) -> Result<(Vec<u8>, T), UpgradeRefusal> {
    let asset = decode_compiled_dialogue_messagepack(bytes).map_err(UpgradeRefusal::Legacy)?;
    let original = asset
        .content_fingerprint()
        .map_err(|error| UpgradeRefusal::Identity(error.clone()))?;
    let flat = encode_compiled_dialogue(&asset).map_err(UpgradeRefusal::Flat)?;
    let verified = FlatDialogue::read(&flat).map_err(UpgradeRefusal::Flat)?;
    if verified.content_fingerprint() != original {
        return Err(UpgradeRefusal::IdentityMismatch);
    }
    let inspected = inspect(&verified);
    Ok((flat, inspected))
}

/// Decode deterministic v0 `.recitec` MessagePack bytes into a compiled dialogue asset.
fn decode_compiled_dialogue_messagepack(
    bytes: &[u8],
) -> Result<CompiledDialogue, CompiledAssetDecodeError> {
    check_encoded_format(bytes)?;

    let mut cursor = Cursor::new(bytes);
    let mut deserializer = rmp_serde::Deserializer::new(&mut cursor);
    // Tuple tags and child arrays add transport levels to logical condition depth.
    deserializer.set_max_depth(MAX_COMPILED_CONDITION_DEPTH * 4 + 32);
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

    CompiledDialogue::prepare(wire.try_into()?).map_err(|error| match error {
        CompiledAssetEncodeError::UnsupportedFormat {
            format_version,
            compiler_compatibility_version,
        } => CompiledAssetDecodeError::UnsupportedFormat {
            format_version,
            compiler_compatibility_version,
        },
        CompiledAssetEncodeError::InvalidDialogue(reason) => malformed(reason),
        error => malformed(error.to_string()),
    })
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

fn messagepack_asset_format_versions(bytes: &[u8]) -> Option<(u16, u16)> {
    let (rows, mut offset) = messagepack_array_len(bytes)?;
    let (fields, header_len) = messagepack_array_len(bytes.get(offset..)?)?;
    if rows == 0 || fields < 2 {
        return None;
    }
    offset += header_len;
    Some((
        messagepack_u16(bytes, &mut offset)?,
        messagepack_u16(bytes, &mut offset)?,
    ))
}

fn malformed(reason: String) -> CompiledAssetDecodeError {
    CompiledAssetDecodeError::MalformedAsset(reason)
}
