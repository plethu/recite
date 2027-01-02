use super::rows::{choice, line, statement};
use super::tables::*;
use super::tags::{
    MsgAssetEncoding, MsgEffectMode, MsgFingerprint, MsgInspectionEncoding, MsgMatchPattern,
    MsgSchemaFingerprint, MsgSourceSpan,
    values::{MsgScalarValue, MsgValue, arguments},
};
use super::{Project, TableRows};
use crate::compiled::{
    BlockIndex, ChoiceIndex, EffectIndex, LineIndex, MatchArmIndex, MetadataIndex, SourceFileIndex,
    SourceMapIndex, SpeakerIndex, StatementIndex, V0_COMPILED_DIALOGUE_FIELDS,
    views::{
        CanonicalTable, DialogueReadError, MatchPatternView, MetadataValueView, ReasonValueView,
        RowSource, SchemaFingerprintView,
    },
};
use serde::{Serialize, ser::SerializeTuple};

pub(in crate::compiled) struct MsgDialogue<'a> {
    rows: RowSource<'a>,
    ignore_asset_ids: bool,
}

impl<'a> MsgDialogue<'a> {
    pub(in crate::compiled) fn ignoring_asset_ids(rows: RowSource<'a>) -> Self {
        Self {
            rows,
            ignore_asset_ids: true,
        }
    }

    fn table<T: Serialize>(
        &self,
        table: CanonicalTable,
        project: impl Fn(u32) -> Result<T, DialogueReadError> + Clone,
    ) -> impl Serialize {
        TableRows((0..self.rows.count(table)).map(move |index| {
            Project(
                u32::try_from(index)
                    .map_err(|_| DialogueReadError::InvalidRow("canonical table index"))
                    .and_then(&project),
            )
        }))
    }
}

impl<'a> From<RowSource<'a>> for MsgDialogue<'a> {
    fn from(rows: RowSource<'a>) -> Self {
        Self {
            rows,
            ignore_asset_ids: false,
        }
    }
}

impl Serialize for MsgDialogue<'_> {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        use CanonicalTable::*;
        let rows = self.rows;
        let header = rows.header();
        let schema = match header.schema_fingerprint() {
            SchemaFingerprintView::NoSchema => None,
            SchemaFingerprintView::Fingerprint { algorithm, digest } => {
                Some(MsgFingerprint(algorithm, digest))
            }
        };
        let header_row = (
            header.format_version(),
            header.compiler_compatibility_version(),
            MsgAssetEncoding(header.primary_encoding()),
            MsgInspectionEncoding(header.inspection_encoding()),
            header.compiler_version(),
            if self.ignore_asset_ids {
                ""
            } else {
                header.asset_id()
            },
            if self.ignore_asset_ids {
                ""
            } else {
                header.source_map_id()
            },
            MsgSchemaFingerprint(schema),
        );
        let mut tuple = serializer.serialize_tuple(V0_COMPILED_DIALOGUE_FIELDS as usize)?;
        tuple.serialize_element(&header_row)?;
        tuple.serialize_element(&header.default_block().as_u32())?;
        tuple.serialize_element(&self.table(Sources, |index| {
            rows.source(SourceFileIndex::new(index))
                .map(|row| (row.path, MsgFingerprint(row.algorithm, row.digest)))
        }))?;
        tuple.serialize_element(&self.table(Blocks, |index| {
            rows.block(BlockIndex::new(index)).map(|row| {
                (
                    row.id,
                    row.source_file.as_u32(),
                    statement_range(row.statements),
                    metadata_range(row.metadata),
                    row.default_speaker.map(SpeakerIndex::as_u32),
                    row.source_map.as_u32(),
                )
            })
        }))?;
        tuple.serialize_element(&self.table(Statements, |index| {
            rows.statement(StatementIndex::new(index)).map(statement)
        }))?;
        tuple.serialize_element(&self.table(Arms, |index| {
            rows.match_arm(MatchArmIndex::new(index)).map(|row| {
                let pattern = match row.pattern {
                    MatchPatternView::Variant(value) => MsgMatchPattern::Variant(value),
                    MatchPatternView::Wildcard => MsgMatchPattern::Wildcard,
                };
                (
                    pattern,
                    statement_range(row.statements),
                    row.source_map.as_u32(),
                )
            })
        }))?;
        tuple.serialize_element(
            &self.table(Lines, |index| rows.line(LineIndex::new(index)).map(line)),
        )?;
        tuple.serialize_element(&self.table(Choices, |index| {
            rows.choice(ChoiceIndex::new(index)).map(choice)
        }))?;
        tuple.serialize_element(&self.table(Reasons, |index| {
            rows.reason(index).map(|row| (row.id, row.template))
        }))?;
        tuple.serialize_element(&self.table(Mappings, |index| {
            rows.mapping(index).map(|row| {
                let args = TableRows(row.args.serial_rows().map(|binding| {
                    Project(binding.map(|binding| {
                        let value = match binding.value {
                            ReasonValueView::ConditionArg(index) => {
                                MsgAvailabilityReasonArgValue::ConditionArg(index)
                            }
                            ReasonValueView::Literal(value) => {
                                MsgAvailabilityReasonArgValue::Literal(value.into())
                            }
                        };
                        (binding.name, value)
                    }))
                }));
                (row.function, row.reason, args)
            })
        }))?;
        tuple.serialize_element(&self.table(Speakers, |index| {
            rows.speaker(SpeakerIndex::new(index)).map(MsgSpeaker)
        }))?;
        tuple.serialize_element(&self.table(Metadata, |index| {
            rows.metadata_entry(MetadataIndex::new(index)).map(|row| {
                let value = match row.value {
                    MetadataValueView::Scalar(value) => MsgValue::Scalar(value.into()),
                    MetadataValueView::Array(values) => MsgValue::Array(TableRows(
                        values
                            .serial_rows()
                            .map(|value| Project(value.map(MsgScalarValue::from))),
                    )),
                };
                (row.key, value, row.source_map.map(SourceMapIndex::as_u32))
            })
        }))?;
        tuple.serialize_element(&self.table(Effects, |index| {
            rows.effect(EffectIndex::new(index)).map(|row| {
                (
                    row.id,
                    MsgEffectMode(row.mode),
                    row.function,
                    arguments(row.args),
                    row.source_map.as_u32(),
                )
            })
        }))?;
        tuple.serialize_element(&self.table(Spans, |index| {
            rows.source_span(SourceMapIndex::new(index)).map(|row| {
                (
                    row.source_file.as_u32(),
                    MsgSourceSpan(row.file, row.start, row.end),
                )
            })
        }))?;
        for table in [BlockLookup, LineLookup, ChoiceLookup] {
            tuple.serialize_element(&self.table(table, |index| rows.lookup(table, index)))?;
        }
        tuple.end()
    }
}
