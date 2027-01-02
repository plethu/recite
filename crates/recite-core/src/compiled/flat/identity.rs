use std::io::Write;

use crate::compiled::{
    CompiledAssetEncodeError, ContentFingerprint, SourceMapIndex, fingerprint::hash_canonical,
    messagepack::encode::root::MsgDialogue,
};

use super::{
    scene::{Scene, SceneError},
    source_map::SourceMapError,
};

mod control;
mod projection;
mod rows;
#[cfg(test)]
mod tests;

const HASH_BUFFER_CAPACITY: usize = 8 * 1024;

#[derive(Debug, Eq, PartialEq)]
pub(super) enum IdentityError {
    Scene(SceneError),
    SourceMap(SourceMapError),
    Mapping,
    ExpansionBudget,
    MessagePack(CompiledAssetEncodeError),
}

impl From<CompiledAssetEncodeError> for IdentityError {
    fn from(error: CompiledAssetEncodeError) -> Self {
        Self::MessagePack(error)
    }
}

impl<'a> Scene<'a> {
    pub(super) fn read_with_identity(
        bytes: &'a [u8],
        expansion_budget: usize,
    ) -> Result<(Self, ContentFingerprint), IdentityError> {
        let scene = Self::read(bytes).map_err(IdentityError::Scene)?;
        scene.check_expansion(expansion_budget)?;
        let identity =
            hash_canonical(HASH_BUFFER_CAPACITY, |writer| scene.write_validated(writer))?;
        Ok((scene, identity))
    }

    pub(super) fn write_canonical(
        &self,
        expansion_budget: usize,
        writer: &mut impl Write,
    ) -> Result<(), IdentityError> {
        self.check_expansion(expansion_budget)?;
        self.write_validated(writer)
    }

    fn write_validated(&self, writer: &mut impl Write) -> Result<(), IdentityError> {
        rmp_serde::encode::write(writer, &MsgDialogue(self))
            .map_err(|error| CompiledAssetEncodeError::MessagePack(error.to_string()).into())
    }

    fn check_expansion(&self, mut remaining: usize) -> Result<(), IdentityError> {
        for ordinal in 0..self.source_map.len() {
            let span = self
                .source_map
                .get(SourceMapIndex::new(ordinal))
                .map_err(IdentityError::SourceMap)?;
            charge(span.file, &mut remaining)?;
        }
        for ordinal in 0..self.reasons.mapping_count() {
            let mapping = self
                .reasons
                .get_mapping(ordinal)
                .ok_or(IdentityError::Mapping)?;
            charge(mapping.reason, &mut remaining)?;
        }
        Ok(())
    }
}

fn charge(value: &str, remaining: &mut usize) -> Result<(), IdentityError> {
    let len = value.len();
    let prefix = match len {
        0..=31 => 1,
        32..=255 => 2,
        256..=65535 => 3,
        _ => 5,
    };
    *remaining = len
        .checked_add(prefix)
        .and_then(|size| remaining.checked_sub(size))
        .ok_or(IdentityError::ExpansionBudget)?;
    Ok(())
}
