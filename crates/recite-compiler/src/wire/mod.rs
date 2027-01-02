mod inspection;
mod shared;

pub(crate) use inspection::serialize_inspection_json;

use crate::compile::CompileError;
use recite_core::compiled::encode_compiled_dialogue;

pub(crate) fn serialize_asset_bytes(
    dialogue: &recite_core::compiled::CompiledDialogue,
) -> Result<Vec<u8>, CompileError> {
    encode_compiled_dialogue(dialogue)
        .map_err(|error| CompileError::Serialization(error.to_string()))
}
