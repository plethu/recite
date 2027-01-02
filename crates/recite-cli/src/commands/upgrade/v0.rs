//! Offline import of the frozen MessagePack asset format.

use recite_core::compiled::{
    FlatDialogue, decode_compiled_dialogue_messagepack, encode_compiled_dialogue,
};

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
