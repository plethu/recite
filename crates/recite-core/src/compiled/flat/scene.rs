use super::availability_reason::{AvailabilityReasonError, AvailabilityReasons};
use super::block_speaker::{BlockSpeakerError, BlockSpeakerRows};
use super::condition::{ConditionError, Conditions};
use super::effect::{EffectError, Effects};
use super::interpolation::InterpolationError;
use super::metadata::{MetadataError, MetadataRows};
use super::scene_header::{SceneHeaderError, SceneHeaderView};
use super::source_files::SourceFilesError;
use super::source_map::{SourceMap, SourceMapError};
use super::statements::{StatementError, StatementRows};
use super::text_rows::{LineChoiceRows, TextRowError};
use super::{
    Envelope, EnvelopeError, availability_reason, block_speaker, condition, effect, interpolation,
    lookup, metadata, scene_header, source_files, source_map, statements, text_rows,
};

mod encode;
#[cfg(test)]
mod tests;

pub(super) use encode::encode;

const TABLE_COUNT: usize = statements::ARM_TABLE + 1;
const WIDTHS: [u32; TABLE_COUNT] = {
    let mut widths = [0; TABLE_COUNT];
    put(&mut widths, 0, scene_header::SCENE_HEADER_WIDTHS);
    put(
        &mut widths,
        lookup::BLOCK_LOOKUP_TABLE,
        [lookup::LOOKUP_WIDTH; 3],
    );
    put(
        &mut widths,
        source_files::SOURCE_FILE_TABLE,
        source_files::SOURCE_FILE_WIDTHS,
    );
    widths[source_files::SOURCE_MAP_TABLE] = source_map::SOURCE_MAP_WIDTH;
    put(
        &mut widths,
        block_speaker::BLOCK_TABLE,
        block_speaker::BLOCK_SPEAKER_WIDTHS,
    );
    put(
        &mut widths,
        metadata::METADATA_TABLE,
        metadata::METADATA_WIDTHS,
    );
    put(&mut widths, effect::EFFECT_TABLE, effect::EFFECT_WIDTHS);
    put(
        &mut widths,
        condition::ROOT_TABLE,
        condition::CONDITION_WIDTHS,
    );
    put(
        &mut widths,
        availability_reason::REASON_TABLE,
        availability_reason::AVAILABILITY_REASON_WIDTHS,
    );
    put(
        &mut widths,
        interpolation::DESCRIPTOR_TABLE,
        interpolation::INTERPOLATION_WIDTHS,
    );
    put(
        &mut widths,
        text_rows::LINE_TABLE,
        text_rows::TEXT_ROW_WIDTHS,
    );
    put(&mut widths, statements::STATEMENT_TABLE, statements::WIDTHS);
    widths
};

const fn put<const N: usize>(widths: &mut [u32; TABLE_COUNT], start: usize, group: [u32; N]) {
    let mut i = 0;
    while i < N {
        assert!(widths[start + i] == 0, "scene table groups overlap");
        widths[start + i] = group[i];
        i += 1;
    }
}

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
}

impl From<EnvelopeError> for SceneError {
    fn from(error: EnvelopeError) -> Self {
        Self::Envelope(error)
    }
}

#[derive(Debug)]
pub(super) struct Scene<'a> {
    pub(super) header: SceneHeaderView<'a>,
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
        Self::read_tables(&envelope, &mut remaining)
    }

    fn read_tables(envelope: &Envelope<'a>, remaining: &mut usize) -> Result<Self, SceneError> {
        let header = SceneHeaderView::read(envelope).map_err(SceneError::Header)?;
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
