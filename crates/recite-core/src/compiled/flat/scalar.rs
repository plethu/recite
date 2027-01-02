use crate::ScalarValue;

use super::strings::{BodyPool, append_body_string};
use super::{EnvelopeError, word};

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
pub enum ScalarView<'a> {
    String(&'a str),
    Integer(i64),
    Float(f64),
    Boolean(bool),
}

#[inline(always)]
pub(super) fn read<'a>(
    pool: BodyPool<'a>,
    bytes: &[u8; SCALAR_LEN],
) -> Result<ScalarView<'a>, ScalarError> {
    decode::<true>(pool, bytes)
}

#[inline]
pub(super) fn validated<'a>(pool: BodyPool<'a>, bytes: &[u8; SCALAR_LEN]) -> ScalarView<'a> {
    decode::<false>(pool, bytes).unwrap_or_else(|_| unreachable!("validated metadata scalar"))
}

#[inline(always)]
fn decode<'a, const VALIDATE: bool>(
    pool: BodyPool<'a>,
    bytes: &[u8; SCALAR_LEN],
) -> Result<ScalarView<'a>, ScalarError> {
    let tag = word(bytes, 0).ok_or(ScalarError::Tag)?;
    let payload = *bytes.last_chunk::<8>().ok_or(ScalarError::Tag)?;
    match tag {
        STRING => {
            let offset = word(&payload, 0).ok_or(ScalarError::String)?;
            let len = word(&payload, 4).ok_or(ScalarError::String)?;
            let text = if VALIDATE {
                pool.get(offset, len).ok_or(ScalarError::String)?
            } else {
                pool.validated(offset, len)
            };
            Ok(ScalarView::String(text))
        }
        INTEGER => Ok(ScalarView::Integer(i64::from_le_bytes(payload))),
        FLOAT => {
            let number = f64::from_le_bytes(payload);
            if VALIDATE {
                finite(number)?;
            }
            Ok(ScalarView::Float(number))
        }
        BOOLEAN if !VALIDATE => Ok(ScalarView::Boolean(u64::from_le_bytes(payload) != 0)),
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
