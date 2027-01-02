use std::ops::Range;

use recite_core::{
    AvailabilityReasonId,
    compiled::{
        BlockIndex, COMPILED_ASSET_FORMAT_VERSION_V0, COMPILER_COMPATIBILITY_VERSION_V0,
        ChoiceIndex, ChoiceRange, CompiledAssetHeader, CompiledAvailabilityReason, CompiledChoice,
        CompiledConditionAvailabilityReason, CompiledDialogue, CompiledEffect, CompiledLine,
        CompiledMatchArm, CompiledMetadataEntry, CompiledSourceMapEntry, CompiledStatement,
        CompiledValueError, DialogueRef, EffectIndex, LineIndex, MatchArmIndex, MatchArmRange,
        MetadataIndex, MetadataRange, SourceMapIndex, SpeakerIndex, StatementIndex, StatementRange,
        TableRange,
    },
};

use recite_core::compiled::views::DialogueReadError;

use crate::{AssetContentDifference, DialogueError, DialogueSession};

#[cfg(test)]
mod tests;

#[derive(Clone, Copy)]
pub(crate) struct AssetView<'a> {
    asset: &'a CompiledDialogue,
}

impl<'a> AssetView<'a> {
    pub(crate) fn new(asset: &'a CompiledDialogue) -> Result<Self, DialogueError> {
        ensure_supported_header(&asset.header)?;

        Ok(Self { asset })
    }

    pub(crate) fn default_block(self) -> BlockIndex {
        self.asset.default_block
    }

    pub(crate) fn ensure_session_matches(
        self,
        session: &DialogueSession,
    ) -> Result<(), DialogueError> {
        if session.asset_id != self.asset.header.asset_id
            || session.format_version != self.asset.header.format_version
            || session.compiler_compatibility_version
                != self.asset.header.compiler_compatibility_version
        {
            return Err(DialogueError::AssetMismatch {
                expected_asset_id: session.asset_id.as_str().to_owned(),
                actual_asset_id: self.asset.header.asset_id.as_str().to_owned(),
                expected_format_version: session.format_version,
                actual_format_version: self.asset.header.format_version,
                expected_compiler_compatibility_version: session.compiler_compatibility_version,
                actual_compiler_compatibility_version: self
                    .asset
                    .header
                    .compiler_compatibility_version,
            });
        }
        let header = &self.asset.header;
        let header_difference = if session.compiler_version != header.compiler_version {
            Some(AssetContentDifference::CompilerVersion)
        } else if session.source_map_id != header.source_map_id {
            Some(AssetContentDifference::SourceMap)
        } else if session.schema_fingerprint != header.schema_fingerprint {
            Some(AssetContentDifference::SchemaFingerprint)
        } else {
            None
        };
        if let Some(difference) = header_difference {
            return Err(content_mismatch(session, difference));
        }

        let fingerprint = self.asset.content_fingerprint();
        // Start and validated restore bind both private identity fields to one
        // immutable asset. Live sessions cannot deserialize or mutate their
        // source identity, so a matching full-payload digest also covers sources.
        if fingerprint.is_ok_and(|fingerprint| &session.compiled_payload_fingerprint == fingerprint)
        {
            return Ok(());
        }
        // Keep legacy error precedence for foreign or malformed assets.
        if session.sources.as_ref() != self.asset.sources.as_slice() {
            return Err(content_mismatch(
                session,
                AssetContentDifference::SourceFingerprints,
            ));
        }
        fingerprint.map_err(|error| DialogueError::MalformedCompiledAsset {
            reason: error.to_string(),
        })?;
        Err(content_mismatch(
            session,
            AssetContentDifference::CompiledPayload,
        ))
    }

    pub(crate) fn lookup_block(self, block: &str) -> Result<BlockIndex, DialogueError> {
        lookup_block(self.asset.into(), block)
    }

    pub(crate) fn block_at(
        self,
        index: BlockIndex,
    ) -> Result<&'a recite_core::compiled::CompiledBlock, DialogueError> {
        self.asset
            .blocks
            .get(index.as_u32() as usize)
            .ok_or_else(|| malformed(format!("block index {} is out of range", index.as_u32())))
    }

    pub(crate) fn statement_at(
        self,
        index: StatementIndex,
    ) -> Result<&'a CompiledStatement, DialogueError> {
        self.asset
            .statements
            .get(index.as_u32() as usize)
            .ok_or_else(|| {
                malformed(format!(
                    "statement index {} is out of range",
                    index.as_u32()
                ))
            })
    }

    pub(crate) fn line_at(self, index: LineIndex) -> Result<&'a CompiledLine, DialogueError> {
        self.asset
            .lines
            .get(index.as_u32() as usize)
            .ok_or_else(|| malformed(format!("line index {} is out of range", index.as_u32())))
    }

    pub(crate) fn effect_at(self, index: EffectIndex) -> Result<&'a CompiledEffect, DialogueError> {
        self.asset
            .effects
            .get(index.as_u32() as usize)
            .ok_or_else(|| malformed(format!("effect index {} is out of range", index.as_u32())))
    }

    pub(crate) fn speaker_at(
        self,
        index: SpeakerIndex,
    ) -> Result<&'a recite_core::compiled::CompiledSpeaker, DialogueError> {
        self.asset
            .speakers
            .get(index.as_u32() as usize)
            .ok_or_else(|| malformed(format!("speaker index {} is out of range", index.as_u32())))
    }

    pub(crate) fn source_map_at(
        self,
        index: SourceMapIndex,
    ) -> Result<&'a CompiledSourceMapEntry, DialogueError> {
        self.asset
            .source_maps
            .get(index.as_u32() as usize)
            .ok_or_else(|| {
                malformed(format!(
                    "source map index {} is out of range",
                    index.as_u32()
                ))
            })
    }

    pub(crate) fn choices(self, range: ChoiceRange) -> Result<&'a [CompiledChoice], DialogueError> {
        let bounds = table_range(
            "choices",
            self.asset.choices.len(),
            range,
            ChoiceIndex::as_u32,
        )?;

        Ok(&self.asset.choices[bounds])
    }

    pub(crate) fn match_arms(
        self,
        range: MatchArmRange,
    ) -> Result<&'a [CompiledMatchArm], DialogueError> {
        let bounds = table_range(
            "match arms",
            self.asset.match_arms.len(),
            range,
            MatchArmIndex::as_u32,
        )?;

        Ok(&self.asset.match_arms[bounds])
    }

    /// Whether a line with this authored ID exists anywhere in the asset.
    pub(crate) fn has_line(self, line_id: &str) -> bool {
        self.line_row(line_id).is_some()
    }

    /// Whether a choice with this authored ID exists anywhere in the asset.
    pub(crate) fn has_choice(self, choice_id: &str) -> bool {
        self.choice_row(choice_id).is_some()
    }

    /// The line table row of the line with this authored ID.
    pub(crate) fn line_row(self, line_id: &str) -> Option<LineIndex> {
        let lookup = self.asset.line_lookup.as_slice();
        lookup
            .binary_search_by(|entry| entry.id.as_str().cmp(line_id))
            .ok()
            .map(|at| lookup[at].index)
    }

    /// The choice table row of the choice with this authored ID.
    pub(crate) fn choice_row(self, choice_id: &str) -> Option<ChoiceIndex> {
        let lookup = self.asset.choice_lookup.as_slice();
        lookup
            .binary_search_by(|entry| entry.id.as_str().cmp(choice_id))
            .ok()
            .map(|at| lookup[at].index)
    }

    /// Every statement of the asset, in table order.
    pub(crate) fn statements(self) -> &'a [CompiledStatement] {
        &self.asset.statements
    }

    pub(crate) fn availability_reason(
        self,
        reason_id: &AvailabilityReasonId,
    ) -> Option<&'a CompiledAvailabilityReason> {
        self.asset
            .availability_reasons
            .iter()
            .find(|reason| reason.id == *reason_id)
    }

    pub(crate) fn condition_availability_reason(
        self,
        function: &str,
    ) -> Option<&'a CompiledConditionAvailabilityReason> {
        self.asset
            .condition_availability_reasons
            .iter()
            .find(|mapping| mapping.function == function)
    }

    pub(crate) fn metadata_entries(
        self,
        range: MetadataRange,
    ) -> Result<&'a [CompiledMetadataEntry], DialogueError> {
        let bounds = table_range(
            "metadata",
            self.asset.metadata.len(),
            range,
            MetadataIndex::as_u32,
        )?;

        Ok(&self.asset.metadata[bounds])
    }

    pub(crate) fn statement_range(
        self,
        range: StatementRange,
    ) -> Result<Range<usize>, DialogueError> {
        table_range(
            "statements",
            self.asset.statements.len(),
            range,
            StatementIndex::as_u32,
        )
    }
}

fn lookup_block(asset: DialogueRef<'_>, block: &str) -> Result<BlockIndex, DialogueError> {
    match asset.block_index(block) {
        Ok(Some(index)) => Ok(index),
        Ok(None) => Err(DialogueError::UnknownBlock {
            block: block.to_owned(),
        }),
        Err(DialogueReadError::LookupMismatch { index, .. }) => {
            let resolved = asset
                .block(BlockIndex::new(index))
                .map_err(|error| malformed(error.to_string()))?;
            Err(malformed(format!(
                "block lookup entry `{block}` points to block `{}` at index {index}",
                resolved.id
            )))
        }
        Err(error) => Err(malformed(error.to_string())),
    }
}

fn ensure_supported_header(header: &CompiledAssetHeader) -> Result<(), DialogueError> {
    if header.format_version != COMPILED_ASSET_FORMAT_VERSION_V0
        || header.compiler_compatibility_version != COMPILER_COMPATIBILITY_VERSION_V0
    {
        return Err(DialogueError::UnsupportedCompiledFormat {
            format_version: header.format_version,
            compiler_compatibility_version: header.compiler_compatibility_version,
        });
    }

    Ok(())
}

fn table_range<I: Copy>(
    table: &'static str,
    table_len: usize,
    range: TableRange<I>,
    index: impl Fn(I) -> u32,
) -> Result<Range<usize>, DialogueError> {
    let start = index(range.start) as usize;
    let len = range.len as usize;
    let end = start
        .checked_add(len)
        .ok_or_else(|| malformed(format!("{table} range overflows usize")))?;

    if end > table_len {
        return Err(malformed(format!(
            "{table} range {start}..{end} exceeds table length {table_len}"
        )));
    }

    Ok(start..end)
}

fn content_mismatch(
    session: &DialogueSession,
    difference: AssetContentDifference,
) -> DialogueError {
    DialogueError::AssetContentMismatch {
        asset_id: session.asset_id.as_str().to_owned(),
        difference,
    }
}

pub(crate) fn malformed(reason: String) -> DialogueError {
    DialogueError::MalformedCompiledAsset { reason }
}

impl From<CompiledValueError> for DialogueError {
    fn from(error: CompiledValueError) -> Self {
        malformed(error.to_string())
    }
}
