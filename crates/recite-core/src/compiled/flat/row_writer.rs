use std::ops::{Deref, DerefMut};

use super::EnvelopeError;

#[derive(Default)]
pub(super) struct RowWriter<'a> {
    bytes: &'a mut [u8],
    written: usize,
}

impl<'a> RowWriter<'a> {
    pub(super) fn new(bytes: &'a mut [u8]) -> Self {
        Self { bytes, written: 0 }
    }

    #[inline]
    pub(super) fn extend_from_slice(&mut self, bytes: &[u8]) -> Result<(), EnvelopeError> {
        let end = self
            .written
            .checked_add(bytes.len())
            .ok_or(EnvelopeError::Size)?;
        self.bytes
            .get_mut(self.written..end)
            .ok_or(EnvelopeError::Table)?
            .copy_from_slice(bytes);
        self.written = end;
        Ok(())
    }

    pub(super) fn is_complete(&self) -> bool {
        self.written == self.bytes.len()
    }
}

impl Deref for RowWriter<'_> {
    type Target = [u8];

    fn deref(&self) -> &[u8] {
        &self.bytes[..self.written]
    }
}

impl DerefMut for RowWriter<'_> {
    fn deref_mut(&mut self) -> &mut [u8] {
        &mut self.bytes[..self.written]
    }
}
