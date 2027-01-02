use std::io::Write;

use crate::compiled::{
    CompiledAssetEncodeError, ContentFingerprint, SourceMapIndex, fingerprint::hash_canonical,
    messagepack::encode::root::MsgDialogue,
};

use super::{
    availability_reason::AvailabilityReasonError,
    scene::{Scene, SceneError},
};

mod control;
mod projection;
mod rows;
#[cfg(test)]
mod tests;

const HASH_BUFFER_CAPACITY: usize = 8 * 1024;

pub(super) fn expansion_limit(file_len: usize) -> usize {
    let floor = usize::try_from(1u32 << 20).unwrap_or(usize::MAX);
    let ceiling = usize::try_from(u32::MAX).unwrap_or(usize::MAX);
    file_len.saturating_mul(32).max(floor).min(ceiling)
}

impl Scene<'_> {
    pub(super) fn fingerprint(&self) -> Result<ContentFingerprint, CompiledAssetEncodeError> {
        hash_canonical(HASH_BUFFER_CAPACITY, |writer| self.write_canonical(writer))
    }

    pub(super) fn write_canonical(
        &self,
        writer: &mut impl Write,
    ) -> Result<(), CompiledAssetEncodeError> {
        rmp_serde::encode::write(writer, &MsgDialogue(self))
            .map_err(|error| CompiledAssetEncodeError::MessagePack(error.to_string()))
    }

    pub(super) fn check_expansion(&self, limit: usize) -> Result<usize, SceneError> {
        let mut remaining = limit;
        for ordinal in 0..self.source_map.len() {
            let span = self
                .source_map
                .get(SourceMapIndex::new(ordinal))
                .map_err(SceneError::SourceMap)?;
            charge(span.file, &mut remaining).ok_or(SceneError::ExpansionLimit { limit })?;
        }
        for ordinal in 0..self.reasons.mapping_count() {
            let mapping = self
                .reasons
                .get_mapping(ordinal)
                .ok_or(SceneError::Reasons(AvailabilityReasonError::Table))?;
            charge(mapping.reason, &mut remaining).ok_or(SceneError::ExpansionLimit { limit })?;
        }
        Ok(limit - remaining)
    }
}

fn charge(value: &str, remaining: &mut usize) -> Option<()> {
    let len = value.len();
    let prefix = match len {
        0..=31 => 1,
        32..=255 => 2,
        256..=65535 => 3,
        _ => 5,
    };
    *remaining = len
        .checked_add(prefix)
        .and_then(|size| remaining.checked_sub(size))?;
    Some(())
}
