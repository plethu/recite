use std::io::Write;

use crate::compiled::{
    CompiledAssetEncodeError, ContentFingerprint, SourceMapIndex, fingerprint::hash_canonical,
    messagepack::encode::root::MsgDialogue,
};

use super::{
    EnvelopeError,
    availability_reason::AvailabilityReasonError,
    scene::{Scene, SceneError},
    views::RowSource,
    wire_size,
};

#[cfg(test)]
mod tests;

const HASH_BUFFER_CAPACITY: usize = 8 * 1024;

const EXPANSION_FLOOR: u32 = 1 << 20;
const EXPANSION_RATIO: u32 = 32;

pub(super) fn expansion_limit(file_len: usize) -> usize {
    let file_len = u32::try_from(file_len).unwrap_or(u32::MAX);
    let limit = file_len
        .saturating_mul(EXPANSION_RATIO)
        .max(EXPANSION_FLOOR);
    usize::try_from(limit).unwrap_or(usize::MAX)
}

// A zero tail gives densely shared paths and reason IDs enough physical bytes
// to fund canonical expansion. It is outside the envelope and the identity.
fn required_file_len(ordinary_len: usize, expanded_len: usize) -> Result<usize, EnvelopeError> {
    let ordinary = wire_size(ordinary_len)?;
    let expanded = wire_size(expanded_len)?;
    let required = if expanded <= EXPANSION_FLOOR {
        ordinary
    } else {
        ordinary.max(expanded.div_ceil(EXPANSION_RATIO))
    };
    usize::try_from(required).map_err(|_| EnvelopeError::Size)
}

impl Scene<'_> {
    pub(super) fn fingerprint(&self) -> Result<ContentFingerprint, CompiledAssetEncodeError> {
        hash_canonical(HASH_BUFFER_CAPACITY, |writer| self.write_canonical(writer))
    }

    pub(super) fn fingerprint_ignoring_asset_ids(
        &self,
    ) -> Result<ContentFingerprint, CompiledAssetEncodeError> {
        hash_canonical(HASH_BUFFER_CAPACITY, |writer| {
            rmp_serde::encode::write(
                writer,
                &MsgDialogue::ignoring_asset_ids(RowSource::flat(self)),
            )
            .map_err(|error| CompiledAssetEncodeError::MessagePack(error.to_string()))
        })
    }

    pub(super) fn write_canonical(
        &self,
        writer: &mut impl Write,
    ) -> Result<(), CompiledAssetEncodeError> {
        rmp_serde::encode::write(writer, &MsgDialogue::from(RowSource::flat(self)))
            .map_err(|error| CompiledAssetEncodeError::MessagePack(error.to_string()))
    }

    pub(super) fn required_file_len(&self, ordinary_len: usize) -> Result<usize, SceneError> {
        let ceiling = usize::try_from(u32::MAX).unwrap_or(usize::MAX);
        let expanded = self.check_expansion(ceiling).map_err(|error| match error {
            SceneError::ExpansionLimit { .. } => SceneError::ExpansionSize,
            error => error,
        })?;
        Ok(required_file_len(ordinary_len, expanded)?)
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
