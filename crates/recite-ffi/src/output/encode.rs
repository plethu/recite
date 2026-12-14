use std::io::Write;

use recite_adapter::host_output::HostOutputBatch;
use recite_runtime::DialogueEvent;

use super::model::FfiOutputEncodeError;

pub(crate) fn encode_batch(events: Vec<DialogueEvent>) -> Result<Vec<u8>, FfiOutputEncodeError> {
    let mut bytes = Vec::new();
    encode_batch_to_writer(events, &mut bytes)?;
    Ok(bytes)
}

pub(crate) fn encode_batch_to_writer<W: Write + ?Sized>(
    events: Vec<DialogueEvent>,
    writer: &mut W,
) -> Result<(), FfiOutputEncodeError> {
    rmp_serde::encode::write_named(writer, &HostOutputBatch::new(events))
        .map_err(|source| FfiOutputEncodeError { source })
}
