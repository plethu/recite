use crate::ScalarValue;

use super::strings::append_body_string;
use super::{Envelope, EnvelopeError, word};

#[cfg(test)]
mod tests;

pub(super) const SCALAR_WIDTH: u32 = 12;
pub(super) const SCALAR_LEN: usize = SCALAR_WIDTH as usize;
const STRING: u32 = 0;
const INTEGER: u32 = 1;
const FLOAT: u32 = 2;
const BOOLEAN: u32 = 3;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) enum ScalarError {
    Tag,
    String,
    Float,
    Boolean,
    Envelope(EnvelopeError),
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum ScalarView<'a> {
    String(&'a str),
    Integer(i64),
    Float(f64),
    Boolean(bool),
}

pub(super) fn read<'a>(
    envelope: &Envelope<'a>,
    bytes: &[u8; SCALAR_LEN],
) -> Result<ScalarView<'a>, ScalarError> {
    let tag = word(bytes, 0).ok_or(ScalarError::Tag)?;
    let payload = *bytes.last_chunk::<8>().ok_or(ScalarError::Tag)?;
    match tag {
        STRING => {
            let offset = word(&payload, 0).ok_or(ScalarError::String)?;
            let len = word(&payload, 4).ok_or(ScalarError::String)?;
            envelope
                .body_string(offset, len)
                .map(ScalarView::String)
                .ok_or(ScalarError::String)
        }
        INTEGER => Ok(ScalarView::Integer(i64::from_le_bytes(payload))),
        FLOAT => finite(f64::from_le_bytes(payload)).map(ScalarView::Float),
        BOOLEAN => match u64::from_le_bytes(payload) {
            0 => Ok(ScalarView::Boolean(false)),
            1 => Ok(ScalarView::Boolean(true)),
            _ => Err(ScalarError::Boolean),
        },
        _ => Err(ScalarError::Tag),
    }
}

pub(super) fn encode(
    value: &ScalarValue,
    pool: &mut String,
    pool_offset: u32,
) -> Result<[u8; SCALAR_LEN], ScalarError> {
    let (tag, payload) = match value {
        ScalarValue::String(value) => (
            STRING,
            append_body_string(pool, pool_offset, value).map_err(ScalarError::Envelope)?,
        ),
        ScalarValue::Integer(value) => (INTEGER, value.to_le_bytes()),
        ScalarValue::Float(value) => (FLOAT, finite(*value)?.to_le_bytes()),
        ScalarValue::Boolean(value) => (BOOLEAN, u64::from(*value).to_le_bytes()),
    };
    let mut bytes = [0; SCALAR_LEN];
    let (tag_bytes, payload_bytes) = bytes.split_at_mut(4);
    tag_bytes.copy_from_slice(&tag.to_le_bytes());
    payload_bytes.copy_from_slice(&payload);
    Ok(bytes)
}

fn finite(value: f64) -> Result<f64, ScalarError> {
    if value.is_finite() {
        Ok(value)
    } else {
        Err(ScalarError::Float)
    }
}
