use super::RowSource;
use crate::compiled::{
    BlockIndex, ChoiceIndex, LineIndex, SourceFileIndex, SourceMapIndex, SpeakerIndex,
    StatementRange,
};

use super::{
    BlockView, DialogueReadError, DialogueRef, Read, Rows, SourceFileView, SourceMapEntryView, at,
};

impl<'a> DialogueRef<'a> {
    pub fn sources(self) -> Rows<'a, SourceFileView<'a>> {
        let len = self.0.read(
            |asset| asset.sources.len(),
            |scene| scene.source_map.sources().len() as usize,
        );
        Rows::new(self, "source file", 0..len, |asset, index| {
            asset.source(SourceFileIndex::new(index))
        })
    }

    pub fn source(self, index: SourceFileIndex) -> Read<SourceFileView<'a>> {
        self.0.rows().source(index)
    }

    pub fn blocks(self) -> Rows<'a, BlockView<'a>> {
        let len = self.0.read(
            |asset| asset.blocks.len(),
            |scene| scene.blocks.block_count() as usize,
        );
        Rows::new(self, "block", 0..len, |asset, index| {
            asset.block(BlockIndex::new(index))
        })
    }

    #[inline]
    pub fn block(self, index: BlockIndex) -> Read<BlockView<'a>> {
        self.0.rows().block(index)
    }

    /// Read the statement range recorded by a block.
    #[inline]
    pub fn block_statements(self, block: BlockIndex) -> Read<StatementRange> {
        let ordinal = block.as_u32() as usize;
        self.0.read(
            |asset| at(asset.blocks.get(ordinal), "block", ordinal).map(|row| row.statements),
            |scene| at(scene.blocks.block_statements(block), "block", ordinal),
        )
    }

    /// Project only the default speaker of a block.
    #[inline]
    pub fn block_default_speaker(self, block: BlockIndex) -> Read<Option<SpeakerIndex>> {
        let ordinal = block.as_u32() as usize;
        self.0.read(
            |asset| at(asset.blocks.get(ordinal), "block", ordinal).map(|row| row.default_speaker),
            |scene| at(scene.blocks.default_speaker(block), "block", ordinal),
        )
    }

    pub fn speakers(self) -> Rows<'a, &'a str> {
        let len = self.0.read(
            |asset| asset.speakers.len(),
            |scene| scene.blocks.speaker_count() as usize,
        );
        Rows::new(self, "speaker", 0..len, |asset, index| {
            asset.speaker(SpeakerIndex::new(index))
        })
    }

    #[inline]
    pub fn speaker(self, index: SpeakerIndex) -> Read<&'a str> {
        self.0.rows().speaker(index)
    }

    #[inline(always)]
    pub fn source_span(self, index: SourceMapIndex) -> Read<SourceMapEntryView<'a>> {
        self.0.rows().source_span(index)
    }
}

// Owned lookup tables guarantee key order, while callers can construct inconsistent targets.
macro_rules! lookup {
    ($method:ident, $index:ident, $table:ident => $rows:ident, |$scene:ident| $flat:expr, $row:ident, $name:literal) => {
        pub fn $method(self, id: &str) -> Read<Option<$index>> {
            self.0.read(
                |asset| {
                    let lookup = asset.$table.as_slice();
                    let found = lookup
                        .binary_search_by(|entry| entry.id.as_str().cmp(id))
                        .ok()
                        .map(|at| lookup[at].index);
                    if let Some(index) = found
                        && self.$row(index)?.id != id
                    {
                        return Err(DialogueReadError::LookupMismatch {
                            table: $name,
                            index: index.as_u32(),
                        });
                    }
                    if lookup.len() != asset.$rows.len() {
                        return Err(DialogueReadError::LookupLength {
                            table: $name,
                            entries: lookup.len(),
                            rows: asset.$rows.len(),
                        });
                    }
                    Ok(found)
                },
                |$scene| Ok($flat.find(id).map($index::new)),
            )
        }
    };
}

impl DialogueRef<'_> {
    lookup!(
        block_index,
        BlockIndex,
        block_lookup => blocks,
        |scene| &scene.blocks.block_lookup,
        block,
        "block"
    );
    lookup!(
        line_index,
        LineIndex,
        line_lookup => lines,
        |scene| scene.text.line_lookup(),
        line,
        "line"
    );
    lookup!(
        choice_index,
        ChoiceIndex,
        choice_lookup => choices,
        |scene| scene.text.choice_lookup(),
        choice,
        "choice"
    );
}

impl<'a> RowSource<'a> {
    #[inline]
    pub(in crate::compiled) fn source(self, index: SourceFileIndex) -> Read<SourceFileView<'a>> {
        let index_usize = index.as_u32() as usize;
        self.read(
            |asset| {
                at(asset.sources.get(index_usize), "source file", index_usize)
                    .map(SourceFileView::from)
            },
            |scene| {
                at(
                    scene.source_map.sources().get(index),
                    "source file",
                    index_usize,
                )
            },
        )
    }

    #[inline]
    pub(in crate::compiled) fn block(self, index: BlockIndex) -> Read<BlockView<'a>> {
        let index_usize = index.as_u32() as usize;
        self.read(
            |asset| {
                at(asset.blocks.get(index_usize), "block", index_usize).map(|row| BlockView {
                    id: row.id.as_str(),
                    source_file: row.source_file,
                    statements: row.statements,
                    metadata: row.metadata,
                    default_speaker: row.default_speaker,
                    source_map: row.source_map,
                })
            },
            |scene| {
                scene
                    .blocks
                    .block(index)
                    .map_err(|_| DialogueReadError::Index {
                        table: "block",
                        index: index_usize,
                    })
            },
        )
    }

    #[inline]
    pub(in crate::compiled) fn speaker(self, index: SpeakerIndex) -> Read<&'a str> {
        let index_usize = index.as_u32() as usize;
        self.read(
            |asset| {
                at(asset.speakers.get(index_usize), "speaker", index_usize)
                    .map(|row| row.id.as_str())
            },
            |scene| {
                scene
                    .blocks
                    .speaker(index)
                    .map_err(|_| DialogueReadError::Index {
                        table: "speaker",
                        index: index_usize,
                    })
            },
        )
    }

    #[inline]
    pub(in crate::compiled) fn source_span(
        self,
        index: SourceMapIndex,
    ) -> Read<SourceMapEntryView<'a>> {
        let index_usize = index.as_u32() as usize;
        self.read(
            |asset| {
                at(
                    asset.source_maps.get(index_usize),
                    "source map",
                    index_usize,
                )
                .map(|row| SourceMapEntryView {
                    source_file: row.source_file,
                    file: &row.span.file,
                    start: row.span.start,
                    end: row.span.end,
                })
            },
            |scene| {
                scene
                    .source_map
                    .get(index)
                    .map_err(|_| DialogueReadError::Index {
                        table: "source map",
                        index: index_usize,
                    })
            },
        )
    }
}
