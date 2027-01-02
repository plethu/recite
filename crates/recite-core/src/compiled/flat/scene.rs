use super::availability_reason::{AvailabilityReasonError, AvailabilityReasons};
use super::block_speaker::{BlockSpeakerError, BlockSpeakerRows};
use super::condition::{ConditionError, Conditions};
use super::effect::{EffectError, Effects};
use super::interpolation::InterpolationError;
use super::metadata::{MetadataError, MetadataRows};
use super::scene_header::{CompiledAssetHeaderView, SceneHeaderError};
use super::source_files::SourceFilesError;
use super::source_map::{SourceMap, SourceMapError};
use super::statements::{StatementError, StatementRows};
use super::text_rows::{LineChoiceRows, TextRowError};
use super::{Envelope, EnvelopeError, block_speaker, statements, text_rows};

use super::identity::expansion_limit;
use super::schema::WIDTHS;

mod encode;
#[cfg(test)]
mod tests;

pub(super) use encode::encode;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) enum SceneError {
    Envelope(EnvelopeError),
    Header(SceneHeaderError),
    Sources(SourceFilesError),
    SourceMap(SourceMapError),
    Metadata(MetadataError),
    Effects(EffectError),
    Conditions(ConditionError),
    Reasons(AvailabilityReasonError),
    Blocks(BlockSpeakerError),
    Interpolation(InterpolationError),
    Text(TextRowError),
    Statements(StatementError),
    ExpansionLimit { limit: usize },
}

impl From<EnvelopeError> for SceneError {
    fn from(error: EnvelopeError) -> Self {
        Self::Envelope(error)
    }
}

#[derive(Debug)]
pub(super) struct Scene<'a> {
    pub(super) header: CompiledAssetHeaderView<'a>,
    pub(super) source_map: SourceMap<'a>,
    pub(super) metadata: MetadataRows<'a>,
    pub(super) effects: Effects<'a>,
    pub(super) conditions: Conditions<'a>,
    pub(super) reasons: AvailabilityReasons<'a>,
    pub(super) blocks: BlockSpeakerRows<'a>,
    pub(super) text: LineChoiceRows<'a>,
    pub(super) statements: StatementRows<'a>,
}

impl<'a> Scene<'a> {
    pub(super) fn read(bytes: &'a [u8]) -> Result<Self, SceneError> {
        let envelope = Envelope::read(bytes, &WIDTHS)?;
        let mut remaining = envelope.body_strings.len();
        let scene = Self::read_tables(&envelope, &mut remaining)?;
        scene.check_expansion(expansion_limit(bytes.len()))?;
        Ok(scene)
    }

    fn read_tables(envelope: &Envelope<'a>, remaining: &mut usize) -> Result<Self, SceneError> {
        let header = CompiledAssetHeaderView::read(envelope).map_err(SceneError::Header)?;
        let source_map = SourceMap::read(envelope, remaining).map_err(SceneError::SourceMap)?;
        let metadata = MetadataRows::read(envelope, remaining).map_err(SceneError::Metadata)?;
        let effects = Effects::read(envelope, remaining).map_err(SceneError::Effects)?;
        let conditions = Conditions::read(envelope, remaining).map_err(SceneError::Conditions)?;
        let reasons =
            AvailabilityReasons::read(envelope, remaining).map_err(SceneError::Reasons)?;
        let statement_count = envelope
            .table(statements::STATEMENT_TABLE)
            .ok_or(EnvelopeError::Table)?
            .row_count;
        let blocks = BlockSpeakerRows::read(
            envelope,
            block_speaker::RowCounts {
                statements: block_speaker::StatementCount(statement_count),
                metadata: metadata.len(),
            },
            &header,
            &source_map,
            remaining,
        )
        .map_err(SceneError::Blocks)?;
        let text = LineChoiceRows::read(
            envelope,
            text_rows::ReferencedCounts {
                blocks: blocks.block_count(),
                speakers: blocks.speaker_count(),
                metadata: metadata.len(),
                source_maps: source_map.len(),
            },
            &conditions,
            &reasons,
            remaining,
        )
        .map_err(SceneError::Text)?;
        let statements = StatementRows::read(
            envelope,
            statements::ReferencedCounts {
                blocks: blocks.block_count(),
                lines: text.counts().lines,
                choices: text.counts().choices,
                effects: effects.len(),
                source_maps: source_map.len(),
            },
            |index| blocks.block(index).ok().map(|block| block.statements),
            &conditions,
            text.consumed_roots(),
            remaining,
        )
        .map_err(SceneError::Statements)?;
        Ok(Self {
            header,
            source_map,
            metadata,
            effects,
            conditions,
            reasons,
            blocks,
            text,
            statements,
        })
    }
}
