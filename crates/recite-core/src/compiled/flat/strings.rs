use super::{Envelope, EnvelopeError, add_size, index, wire_size};

pub(super) const STRING_REF_LEN: usize = 8;

impl<'a> Envelope<'a> {
    pub(super) fn body_string(&self, offset: u32, len: u32) -> Option<&'a str> {
        let end = offset.checked_add(len)?;
        let start = index(offset.checked_sub(self.pool_offset)?).ok()?;
        let end = index(end.checked_sub(self.pool_offset)?).ok()?;
        self.body_strings.get(start..end)
    }
}

pub(super) fn append_body_string(
    pool: &mut String,
    pool_offset: u32,
    value: &str,
) -> Result<[u8; STRING_REF_LEN], EnvelopeError> {
    let offset = add_size(pool_offset, wire_size(pool.len())?)?;
    let len = wire_size(value.len())?;
    add_size(offset, len)?;
    pool.try_reserve(value.len())
        .map_err(|_| EnvelopeError::Allocation)?;
    pool.push_str(value);

    let mut reference = [0; STRING_REF_LEN];
    let (offset_bytes, len_bytes) = reference.split_at_mut(4);
    offset_bytes.copy_from_slice(&offset.to_le_bytes());
    len_bytes.copy_from_slice(&len.to_le_bytes());
    Ok(reference)
}

pub(super) fn charge_string(value: &str, remaining: &mut usize) -> Option<()> {
    *remaining = remaining.checked_sub(value.len())?;
    Some(())
}
