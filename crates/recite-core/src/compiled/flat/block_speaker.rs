use crate::compiled::{
    BlockIndex, CompiledBlock, CompiledSpeaker, MetadataIndex, MetadataRange, SourceFileIndex,
    SourceMapIndex, SpeakerIndex, StatementIndex, StatementRange,
};

use super::row_writer::RowWriter;

use super::checked_range;
use super::lookup::{BLOCK_LOOKUP_TABLE, Lookup, LookupError};
use super::scene_header::CompiledAssetHeaderView;
use super::source_files::SOURCE_MAP_TABLE;
use super::source_map::SourceMap;
use super::strings::{BodyPool, StringBudget, append_body_string};
use super::{Envelope, EnvelopeError, Table, index, row_bytes, wire_size, word};

#[cfg(test)]
mod tests;

pub(super) const BLOCK_TABLE: usize = SOURCE_MAP_TABLE + 1;
pub(super) const SPEAKER_TABLE: usize = BLOCK_TABLE + 1;
const BLOCK_WIDTH: u32 = 36;
const SPEAKER_WIDTH: u32 = 8;
pub(super) const BLOCK_SPEAKER_WIDTHS: [u32; 2] = [BLOCK_WIDTH, SPEAKER_WIDTH];
const NO_SPEAKER: u32 = u32::MAX;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) enum BlockSpeakerError {
    Table,
    DefaultBlock,
    Id,
    StringBudget,
    SourceFile,
    SourceMap,
    Speaker,
    Statements,
    Metadata,
    Lookup(LookupError),
}

#[derive(Clone, Copy)]
pub(super) struct StatementCount(pub(super) u32);

#[derive(Clone, Copy)]
pub(super) struct RowCounts {
    pub(super) statements: StatementCount,
    pub(super) metadata: u32,
}

#[derive(Debug, Eq, PartialEq)]
pub struct BlockView<'a> {
    pub id: &'a str,
    pub source_file: SourceFileIndex,
    pub statements: StatementRange,
    pub metadata: MetadataRange,
    pub default_speaker: Option<SpeakerIndex>,
    pub source_map: SourceMapIndex,
}

#[derive(Debug)]
pub(super) struct BlockSpeakerRows<'a> {
    pool: BodyPool<'a>,
    blocks: Table<'a>,
    speakers: Table<'a>,
    pub(super) block_lookup: Lookup<'a>,
}

impl<'a> BlockSpeakerRows<'a> {
    pub(super) fn read(
        envelope: &Envelope<'a>,
        counts: RowCounts,
        header: &CompiledAssetHeaderView<'a>,
        source_map: &SourceMap<'a>,
        remaining: &mut StringBudget,
    ) -> Result<Self, BlockSpeakerError> {
        let blocks = envelope
            .table(BLOCK_TABLE)
            .ok_or(BlockSpeakerError::Table)?;
        let speakers = envelope
            .table(SPEAKER_TABLE)
            .ok_or(BlockSpeakerError::Table)?;
        if [blocks.row_width, speakers.row_width] != BLOCK_SPEAKER_WIDTHS {
            return Err(BlockSpeakerError::Table);
        }
        if header.default_block.as_u32() >= blocks.row_count {
            return Err(BlockSpeakerError::DefaultBlock);
        }
        let pool = envelope.body_pool();
        let mut budget = *remaining;
        for table in [&blocks, &speakers] {
            for ordinal in 0..table.row_count {
                let row = table.row(ordinal).ok_or(BlockSpeakerError::Table)?;
                let id = row_id(pool, row).ok_or(BlockSpeakerError::Id)?;
                budget.charge(id).ok_or(BlockSpeakerError::StringBudget)?;
            }
        }
        let block_lookup = Lookup::read(
            envelope,
            BLOCK_LOOKUP_TABLE,
            blocks.row_count,
            &mut budget,
            |target| row_id(pool, blocks.row(target)?),
        )
        .map_err(BlockSpeakerError::Lookup)?;
        let rows = Self {
            pool,
            blocks,
            speakers,
            block_lookup,
        };
        rows.validate(source_map, counts)?;
        *remaining = budget;
        Ok(rows)
    }

    fn validate(
        &self,
        source_map: &SourceMap<'_>,
        counts: RowCounts,
    ) -> Result<(), BlockSpeakerError> {
        for ordinal in 0..self.blocks.row_count {
            let block = self.block(BlockIndex::new(ordinal))?;
            validate_id(block.id)?;
            if block.source_file.as_u32() >= source_map.sources().len() {
                return Err(BlockSpeakerError::SourceFile);
            }
            if block.source_map.as_u32() >= source_map.len() {
                return Err(BlockSpeakerError::SourceMap);
            }
            if block
                .default_speaker
                .is_some_and(|speaker| speaker.as_u32() >= self.speakers.row_count)
            {
                return Err(BlockSpeakerError::Speaker);
            }
            if checked_range(
                block.statements.start.as_u32(),
                block.statements.len,
                counts.statements.0,
            )
            .is_none()
            {
                return Err(BlockSpeakerError::Statements);
            }
            if checked_range(
                block.metadata.start.as_u32(),
                block.metadata.len,
                counts.metadata,
            )
            .is_none()
            {
                return Err(BlockSpeakerError::Metadata);
            }
        }
        for ordinal in 0..self.speakers.row_count {
            validate_id(self.speaker(SpeakerIndex::new(ordinal))?)?;
        }
        Ok(())
    }

    pub(super) fn block_count(&self) -> u32 {
        self.blocks.row_count
    }

    pub(super) fn speaker_count(&self) -> u32 {
        self.speakers.row_count
    }

    #[inline]
    pub(super) fn block(&self, block: BlockIndex) -> Result<BlockView<'a>, BlockSpeakerError> {
        let row = self
            .blocks
            .fixed_row::<{ BLOCK_WIDTH as usize }>(block.as_u32())
            .ok_or(BlockSpeakerError::Table)?;
        let [
            _,
            _,
            source_file,
            statements_start,
            statements_len,
            metadata_start,
            metadata_len,
            speaker,
            source_map,
        ] = row.as_chunks::<4>().0
        else {
            return Err(BlockSpeakerError::Table);
        };
        let speaker = u32::from_le_bytes(*speaker);
        Ok(BlockView {
            id: row_id(self.pool, row).ok_or(BlockSpeakerError::Id)?,
            source_file: SourceFileIndex::new(u32::from_le_bytes(*source_file)),
            statements: StatementRange::new(
                StatementIndex::new(u32::from_le_bytes(*statements_start)),
                u32::from_le_bytes(*statements_len),
            ),
            metadata: MetadataRange::new(
                MetadataIndex::new(u32::from_le_bytes(*metadata_start)),
                u32::from_le_bytes(*metadata_len),
            ),
            default_speaker: (speaker != NO_SPEAKER).then_some(SpeakerIndex::new(speaker)),
            source_map: SourceMapIndex::new(u32::from_le_bytes(*source_map)),
        })
    }

    #[inline]
    pub(super) fn speaker(&self, speaker: SpeakerIndex) -> Result<&'a str, BlockSpeakerError> {
        let row = self
            .speakers
            .fixed_row::<{ SPEAKER_WIDTH as usize }>(speaker.as_u32())
            .ok_or(BlockSpeakerError::Table)?;
        row_id(self.pool, row).ok_or(BlockSpeakerError::Id)
    }

    #[inline]
    pub(super) fn block_statements(&self, block: BlockIndex) -> Option<StatementRange> {
        let row = self
            .blocks
            .fixed_row::<{ BLOCK_WIDTH as usize }>(block.as_u32())?;
        Some(StatementRange::new(
            StatementIndex::new(word(row, 12)?),
            word(row, 16)?,
        ))
    }

    #[inline]
    pub(super) fn default_speaker(&self, block: BlockIndex) -> Option<Option<SpeakerIndex>> {
        let row = self
            .blocks
            .fixed_row::<{ BLOCK_WIDTH as usize }>(block.as_u32())?;
        let speaker = word(row, 28)?;
        Some((speaker != NO_SPEAKER).then_some(SpeakerIndex::new(speaker)))
    }
}

#[inline]
fn row_id<'a>(pool: BodyPool<'a>, row: &[u8]) -> Option<&'a str> {
    pool.get(word(row, 0)?, word(row, 4)?)
}

fn validate_id(id: &str) -> Result<(), BlockSpeakerError> {
    if id.trim().is_empty() {
        return Err(BlockSpeakerError::Id);
    }
    Ok(())
}

pub(super) fn table_byte_lengths(
    blocks: usize,
    speakers: usize,
) -> Result<[usize; 2], EnvelopeError> {
    Ok([
        index(row_bytes(wire_size(blocks)?, BLOCK_WIDTH)?)?,
        index(row_bytes(wire_size(speakers)?, SPEAKER_WIDTH)?)?,
    ])
}

pub(super) fn encode_into(
    blocks: &[CompiledBlock],
    speakers: &[CompiledSpeaker],
    pool: &mut String,
    pool_offset: u32,
    tables: &mut [RowWriter<'_>; 2],
) -> Result<(), EnvelopeError> {
    let [block_rows, speaker_rows] = tables;
    let initial_len = pool.len();
    let result = (|| {
        for block in blocks {
            let speaker = match block.default_speaker {
                Some(speaker) if speaker.as_u32() == NO_SPEAKER => {
                    return Err(EnvelopeError::Table);
                }
                Some(speaker) => speaker.as_u32(),
                None => NO_SPEAKER,
            };
            block_rows.extend_from_slice(&append_body_string(
                pool,
                pool_offset,
                block.id.as_str(),
            )?)?;
            for value in [
                block.source_file.as_u32(),
                block.statements.start.as_u32(),
                block.statements.len,
                block.metadata.start.as_u32(),
                block.metadata.len,
                speaker,
                block.source_map.as_u32(),
            ] {
                block_rows.extend_from_slice(&value.to_le_bytes())?;
            }
        }
        for speaker in speakers {
            speaker_rows.extend_from_slice(&append_body_string(
                pool,
                pool_offset,
                speaker.id.as_str(),
            )?)?;
        }
        Ok(())
    })();
    if result.is_err() {
        pool.truncate(initial_len);
    }
    result?;
    Ok(())
}
