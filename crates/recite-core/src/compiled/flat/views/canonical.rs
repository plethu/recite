use super::{DialogueReadError, MappingView, Read, ReasonBindings, ReasonView, RowSource};

#[derive(Clone, Copy)]
pub(in crate::compiled) enum CanonicalTable {
    Sources,
    Blocks,
    Statements,
    Arms,
    Lines,
    Choices,
    Reasons,
    Mappings,
    Speakers,
    Metadata,
    Effects,
    Spans,
    BlockLookup,
    LineLookup,
    ChoiceLookup,
}

impl<'a> RowSource<'a> {
    pub(in crate::compiled) fn count(self, table: CanonicalTable) -> usize {
        use CanonicalTable::*;
        self.read(
            |asset| match table {
                Sources => asset.sources.len(),
                Blocks => asset.blocks.len(),
                Statements => asset.statements.len(),
                Arms => asset.match_arms.len(),
                Lines => asset.lines.len(),
                Choices => asset.choices.len(),
                Reasons => asset.availability_reasons.len(),
                Mappings => asset.condition_availability_reasons.len(),
                Speakers => asset.speakers.len(),
                Metadata => asset.metadata.len(),
                Effects => asset.effects.len(),
                Spans => asset.source_maps.len(),
                BlockLookup => asset.block_lookup.as_slice().len(),
                LineLookup => asset.line_lookup.as_slice().len(),
                ChoiceLookup => asset.choice_lookup.as_slice().len(),
            },
            |scene| match table {
                Sources => scene.source_map.sources().len(),
                Blocks => scene.blocks.block_count(),
                Statements => scene.statements.statement_count(),
                Arms => scene.statements.arm_count(),
                Lines => scene.text.counts().lines,
                Choices => scene.text.counts().choices,
                Reasons => scene.reasons.reason_count(),
                Mappings => scene.reasons.mapping_count(),
                Speakers => scene.blocks.speaker_count(),
                Metadata => scene.metadata.len(),
                Effects => scene.effects.len(),
                Spans => scene.source_map.len(),
                BlockLookup => scene.blocks.block_lookup.len(),
                LineLookup => scene.text.line_lookup().len(),
                ChoiceLookup => scene.text.choice_lookup().len(),
            } as usize,
        )
    }

    pub(in crate::compiled) fn reason(self, index: u32) -> Read<ReasonView<'a>> {
        self.read(
            |asset| {
                asset
                    .availability_reasons
                    .get(index as usize)
                    .map(|row| ReasonView {
                        id: row.id.as_str(),
                        template: &row.template,
                    })
            },
            |scene| scene.reasons.get_reason(index),
        )
        .ok_or(DialogueReadError::InvalidRow("reason"))
    }

    pub(in crate::compiled) fn mapping(self, index: u32) -> Read<MappingView<'a>> {
        self.read(
            |asset| {
                asset
                    .condition_availability_reasons
                    .get(index as usize)
                    .map(|row| MappingView {
                        function: &row.function,
                        reason: row.reason.as_str(),
                        args: ReasonBindings::owned(&row.args),
                    })
            },
            |scene| scene.reasons.get_mapping(index).map(Into::into),
        )
        .ok_or(DialogueReadError::InvalidRow("reason mapping"))
    }

    pub(in crate::compiled) fn lookup(
        self,
        table: CanonicalTable,
        ordinal: u32,
    ) -> Read<(&'a str, u32)> {
        use CanonicalTable::*;
        let index = ordinal as usize;
        self.read(
            |asset| {
                match table {
                    BlockLookup => asset
                        .block_lookup
                        .as_slice()
                        .get(index)
                        .map(|row| (row.id.as_str(), row.index.as_u32())),
                    LineLookup => asset
                        .line_lookup
                        .as_slice()
                        .get(index)
                        .map(|row| (row.id.as_str(), row.index.as_u32())),
                    ChoiceLookup => asset
                        .choice_lookup
                        .as_slice()
                        .get(index)
                        .map(|row| (row.id.as_str(), row.index.as_u32())),
                    _ => None,
                }
                .ok_or(DialogueReadError::InvalidRow("lookup"))
            },
            |scene| {
                match table {
                    BlockLookup => scene.blocks.block_lookup.entry(ordinal),
                    LineLookup => scene.text.line_lookup().entry(ordinal),
                    ChoiceLookup => scene.text.choice_lookup().entry(ordinal),
                    _ => return Err(DialogueReadError::InvalidRow("lookup table")),
                }
                .map_err(|_| DialogueReadError::InvalidRow("lookup"))
            },
        )
    }
}
