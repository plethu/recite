use std::ops::Range;

use recite_core::{
    SourceSpan,
    compiled::{
        BlockIndex, COMPILED_ASSET_FORMAT_VERSION_V0, COMPILER_COMPATIBILITY_VERSION_V0,
        ChoiceIndex, ChoiceRange, CompiledAssetHeaderView, CompiledValueError, DialogueRef,
        EffectIndex, LineIndex, MatchArmRange, MetadataRange, SourceMapIndex, SpeakerIndex,
        StatementIndex, StatementRange,
        views::{
            BlockView, ChoiceView, DialogueReadError, EffectView, LineView, MappingView,
            MatchArmView, MetadataView, ReasonView, Rows, SchemaFingerprintView, StatementView,
        },
    },
};

use crate::{AssetContentDifference, DialogueError, DialogueSession};

#[cfg(test)]
mod tests;

#[derive(Clone, Copy)]
pub(crate) struct AssetView<'a> {
    asset: DialogueRef<'a>,
}

impl<'a> AssetView<'a> {
    pub(crate) fn new(asset: impl Into<DialogueRef<'a>>) -> Result<Self, DialogueError> {
        let asset = asset.into();
        let header = asset.header();
        check_header(header)?;
        Ok(Self { asset })
    }

    pub(crate) fn matching(
        asset: DialogueRef<'a>,
        session: &DialogueSession,
    ) -> Result<Self, DialogueError> {
        let view = Self { asset };
        // Sessions take their header and digest from the same asset. A flat
        // digest covers that header and all sources, and admission has run.
        if asset.flat_content_fingerprint() == Some(&session.compiled_payload_fingerprint) {
            return Ok(view);
        }
        let header = asset.header();
        check_header(header)?;
        view.check_session_header_and_content(session, header)?;
        Ok(view)
    }

    pub(crate) fn dialogue(self) -> DialogueRef<'a> {
        self.asset
    }

    pub(crate) fn header(self) -> CompiledAssetHeaderView<'a> {
        self.asset.header()
    }

    pub(crate) fn default_block(self) -> BlockIndex {
        self.asset.default_block()
    }

    pub(crate) fn ensure_session_matches(
        self,
        session: &DialogueSession,
    ) -> Result<(), DialogueError> {
        self.check_session_header_and_content(session, self.header())
    }

    fn check_session_header_and_content(
        self,
        session: &DialogueSession,
        header: CompiledAssetHeaderView<'_>,
    ) -> Result<(), DialogueError> {
        if session.asset_id.as_str() != header.asset_id()
            || session.format_version != header.format_version()
            || session.compiler_compatibility_version != header.compiler_compatibility_version()
        {
            return Err(DialogueError::AssetMismatch {
                expected_asset_id: session.asset_id.as_str().to_owned(),
                actual_asset_id: header.asset_id().to_owned(),
                expected_format_version: session.format_version,
                actual_format_version: header.format_version(),
                expected_compiler_compatibility_version: session.compiler_compatibility_version,
                actual_compiler_compatibility_version: header.compiler_compatibility_version(),
            });
        }
        let header_difference = if session.compiler_version.as_str() != header.compiler_version() {
            Some(AssetContentDifference::CompilerVersion)
        } else if session.source_map_id.as_str() != header.source_map_id() {
            Some(AssetContentDifference::SourceMap)
        } else if SchemaFingerprintView::from(&session.schema_fingerprint)
            != header.schema_fingerprint()
        {
            Some(AssetContentDifference::SchemaFingerprint)
        } else {
            None
        };
        if let Some(difference) = header_difference {
            return Err(content_mismatch(session, difference));
        }
        let fingerprint = self.asset.content_fingerprint();
        if fingerprint.is_ok_and(|fingerprint| &session.compiled_payload_fingerprint == fingerprint)
        {
            return Ok(());
        }
        if session.source_digest != self.asset.source_digest() {
            return Err(content_mismatch(
                session,
                AssetContentDifference::SourceFingerprints,
            ));
        }
        fingerprint.map_err(|error| malformed(error.to_string()))?;
        Err(content_mismatch(
            session,
            AssetContentDifference::CompiledPayload,
        ))
    }

    pub(crate) fn lookup_block(self, block: &str) -> Result<BlockIndex, DialogueError> {
        lookup_block(self.asset, block)
    }

    pub(crate) fn block_at(self, index: BlockIndex) -> Result<BlockView<'a>, DialogueError> {
        Ok(self.asset.block(index)?)
    }

    #[inline(always)]
    pub(crate) fn statement_at(
        self,
        index: StatementIndex,
    ) -> Result<StatementView<'a>, DialogueError> {
        Ok(self.asset.statement(index)?)
    }

    #[inline(always)]
    pub(crate) fn line_at(self, index: LineIndex) -> Result<LineView<'a>, DialogueError> {
        Ok(self.asset.line(index)?)
    }

    pub(crate) fn effect_at(self, index: EffectIndex) -> Result<EffectView<'a>, DialogueError> {
        Ok(self.asset.effect(index)?)
    }

    #[inline(always)]
    pub(crate) fn speaker_at(self, index: SpeakerIndex) -> Result<&'a str, DialogueError> {
        Ok(self.asset.speaker(index)?)
    }

    #[inline(always)]
    pub(crate) fn source_span(self, index: SourceMapIndex) -> Result<SourceSpan, DialogueError> {
        let span = self.asset.source_span(index)?;
        Ok(SourceSpan::new(span.file, span.start, span.end))
    }

    pub(crate) fn choices(
        self,
        range: ChoiceRange,
    ) -> Result<Rows<'a, ChoiceView<'a>>, DialogueError> {
        Ok(self.asset.choices(range)?)
    }

    pub(crate) fn match_arms(
        self,
        range: MatchArmRange,
    ) -> Result<Rows<'a, MatchArmView<'a>>, DialogueError> {
        Ok(self.asset.match_arms(range)?)
    }

    pub(crate) fn line_row(self, id: &str) -> Result<Option<LineIndex>, DialogueError> {
        Ok(self.asset.line_index(id)?)
    }

    pub(crate) fn choice_row(self, id: &str) -> Result<Option<ChoiceIndex>, DialogueError> {
        Ok(self.asset.choice_index(id)?)
    }

    pub(crate) fn statements(self) -> Rows<'a, StatementView<'a>> {
        self.asset.statements()
    }

    pub(crate) fn availability_reason(self, id: &str) -> Option<ReasonView<'a>> {
        self.asset.availability_reason(id)
    }

    pub(crate) fn condition_availability_reason(self, function: &str) -> Option<MappingView<'a>> {
        self.asset.condition_availability_reason(function)
    }

    #[inline(always)]
    pub(crate) fn metadata_entries(
        self,
        range: MetadataRange,
    ) -> Result<Rows<'a, MetadataView<'a>>, DialogueError> {
        Ok(self.asset.metadata(range)?)
    }

    pub(crate) fn statement_range(
        self,
        range: StatementRange,
    ) -> Result<Range<usize>, DialogueError> {
        let rows = self.asset.statements_in(range)?;
        let start = range.start.as_u32() as usize;
        Ok(start..start + rows.len())
    }
}

#[inline]
fn check_header(header: CompiledAssetHeaderView<'_>) -> Result<(), DialogueError> {
    if header.format_version() != COMPILED_ASSET_FORMAT_VERSION_V0
        || header.compiler_compatibility_version() != COMPILER_COMPATIBILITY_VERSION_V0
    {
        return Err(DialogueError::UnsupportedCompiledFormat {
            format_version: header.format_version(),
            compiler_compatibility_version: header.compiler_compatibility_version(),
        });
    }
    Ok(())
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

impl From<DialogueReadError> for DialogueError {
    fn from(error: DialogueReadError) -> Self {
        match error {
            DialogueReadError::Range {
                table,
                start,
                len,
                table_len,
            } => {
                let start = start as usize;
                match start.checked_add(len as usize) {
                    Some(end) => malformed(format!(
                        "{table} range {start}..{end} exceeds table length {table_len}"
                    )),
                    None => malformed(format!("{table} range overflows usize")),
                }
            }
            DialogueReadError::InvalidRow("condition depth") => Self::ConditionDepthLimitExceeded {
                limit: recite_core::compiled::MAX_COMPILED_CONDITION_DEPTH,
            },
            _ => malformed(error.to_string()),
        }
    }
}

impl From<recite_core::CoreValueError> for DialogueError {
    fn from(error: recite_core::CoreValueError) -> Self {
        malformed(error.to_string())
    }
}
