use super::{Envelope, EnvelopeError, add_size, index, wire_size};

pub(super) const STRING_REF_LEN: usize = 8;

#[derive(Clone, Copy, Debug)]
pub(super) struct BodyPool<'a> {
    offset: u32,
    text: &'a str,
}

impl<'a> BodyPool<'a> {
    pub(super) fn new(offset: u32, text: &'a str) -> Self {
        Self { offset, text }
    }

    #[inline]
    pub(super) fn get(self, offset: u32, len: u32) -> Option<&'a str> {
        let start = offset.checked_sub(self.offset)?;
        let end = index(start.checked_add(len)?).ok()?;
        let start = index(start).ok()?;
        self.text.get(start..end)
    }

    // A validated row's reference lies wholly inside this pool.
    #[inline]
    pub(super) fn validated(self, offset: u32, len: u32) -> &'a str {
        let start = (offset - self.offset) as usize;
        &self.text[start..start + len as usize]
    }
}

impl<'a> Envelope<'a> {
    pub(super) fn string_budget(&self) -> StringBudget {
        StringBudget::new(self.body_strings.len())
    }

    pub(super) fn body_pool(&self) -> BodyPool<'a> {
        BodyPool::new(self.pool_offset, self.body_strings)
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

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) struct StringBudget {
    remaining: usize,
    last_end: usize,
}

impl StringBudget {
    pub(super) fn new(remaining: usize) -> Self {
        Self {
            remaining,
            last_end: 0,
        }
    }

    pub(super) fn charge(&mut self, value: &str) -> Option<()> {
        self.remaining = self.remaining.checked_sub(value.len())?;
        self.last_end = self.last_end.max(nonempty_end(value));
        Some(())
    }

    pub(super) fn remaining(self) -> usize {
        self.remaining
    }

    pub(super) fn covers(self, body: &str) -> bool {
        // Aliases can exhaust the charge without reaching the declared body end.
        self.remaining() == 0 && self.last_end == nonempty_end(body)
    }
}

fn nonempty_end(value: &str) -> usize {
    if value.is_empty() {
        return 0;
    }
    // Compare addresses of validated subslices of the same body pool.
    value.as_bytes().as_ptr_range().end.addr()
}
