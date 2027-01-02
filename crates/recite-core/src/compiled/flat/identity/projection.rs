use serde::Serialize;

use crate::compiled::{
    BlockIndex, ChoiceIndex, EffectIndex, LineIndex, MatchArmIndex, MetadataIndex, SourceFileIndex,
    SourceMapIndex, SpeakerIndex, StatementIndex,
    messagepack::encode::{
        TableRows,
        root::{DialogueRows, MsgBlock, MsgHeader, MsgMatchArm, MsgSourceFile},
        tables::{
            MsgAvailabilityReason, MsgAvailabilityReasonArgBinding, MsgAvailabilityReasonArgValue,
            MsgConditionAvailabilityReason, MsgEffect, MsgLookupEntry, MsgMetadataEntry,
            MsgSourceMapEntry, MsgSpeaker, metadata_range, statement_range,
        },
        tags::{
            MsgAssetEncoding, MsgEffectMode, MsgFingerprint, MsgInspectionEncoding,
            MsgMatchPattern, MsgSchemaFingerprint, MsgSourceSpan, values::MsgValue,
        },
    },
};

use super::super::{
    availability_reason::{BindingView, ReasonValueView},
    lookup::Lookup,
    metadata::MetadataValueView,
    scene::Scene,
    scene_header::SchemaFingerprintView,
    statements::Pattern,
};
use super::{
    control::{Project, arguments, scalar},
    rows,
};

fn lookups<'s, 'a>(lookup: &'s Lookup<'a>) -> impl Serialize + use<'s, 'a> {
    TableRows((0..lookup.len()).map(|ordinal| {
        Project(
            lookup
                .entry(ordinal)
                .map(|(id, target)| MsgLookupEntry(id, target)),
        )
    }))
}

impl DialogueRows for Scene<'_> {
    fn header(&self) -> impl Serialize + '_ {
        let header = &self.header;
        let schema = match header.schema_fingerprint {
            SchemaFingerprintView::NoSchema => None,
            SchemaFingerprintView::Fingerprint { algorithm, digest } => {
                Some(MsgFingerprint(algorithm, digest))
            }
        };
        MsgHeader(
            header.format_version,
            header.compiler_compatibility_version,
            MsgAssetEncoding(header.primary_encoding),
            MsgInspectionEncoding(header.inspection_encoding),
            header.compiler_version,
            header.asset_id,
            header.source_map_id,
            MsgSchemaFingerprint(schema),
        )
    }

    fn default_block(&self) -> impl Serialize + '_ {
        self.header.default_block.as_u32()
    }

    fn sources(&self) -> impl Serialize + '_ {
        let sources = self.source_map.sources();
        TableRows((0..sources.len()).map(|ordinal| {
            Project(
                sources
                    .get(SourceFileIndex::new(ordinal))
                    .map(|row| MsgSourceFile(row.path, MsgFingerprint(row.algorithm, row.digest)))
                    .ok_or("source row"),
            )
        }))
    }

    fn blocks(&self) -> impl Serialize + '_ {
        TableRows((0..self.blocks.block_count()).map(|ordinal| {
            Project(self.blocks.block(BlockIndex::new(ordinal)).map(|row| {
                MsgBlock(
                    row.id,
                    row.source_file.as_u32(),
                    statement_range(row.statements),
                    metadata_range(row.metadata),
                    row.default_speaker.map(SpeakerIndex::as_u32),
                    row.source_map.as_u32(),
                )
            }))
        }))
    }

    fn statements(&self) -> impl Serialize + '_ {
        TableRows((0..self.statements.statement_count()).map(|ordinal| {
            Project(
                self.statements
                    .statement(StatementIndex::new(ordinal))
                    .map(|row| Project(rows::statement(row, &self.conditions))),
            )
        }))
    }

    fn match_arms(&self) -> impl Serialize + '_ {
        TableRows((0..self.statements.arm_count()).map(|ordinal| {
            Project(self.statements.arm(MatchArmIndex::new(ordinal)).map(|row| {
                let pattern = match row.pattern {
                    Pattern::Variant(value) => MsgMatchPattern::Variant(value),
                    Pattern::Wildcard => MsgMatchPattern::Wildcard,
                };
                MsgMatchArm(
                    pattern,
                    statement_range(row.statements),
                    row.source_map.as_u32(),
                )
            }))
        }))
    }

    fn lines(&self) -> impl Serialize + '_ {
        TableRows((0..self.text.counts().lines).map(|ordinal| {
            Project(
                self.text
                    .line(LineIndex::new(ordinal))
                    .map(rows::line)
                    .ok_or("line row"),
            )
        }))
    }

    fn choices(&self) -> impl Serialize + '_ {
        TableRows((0..self.text.counts().choices).map(|ordinal| {
            Project(
                self.text
                    .choice(ChoiceIndex::new(ordinal))
                    .map(|row| Project(rows::choice(row, &self.conditions)))
                    .ok_or("choice row"),
            )
        }))
    }

    fn availability_reasons(&self) -> impl Serialize + '_ {
        TableRows((0..self.reasons.reason_count()).map(|ordinal| {
            Project(
                self.reasons
                    .get_reason(ordinal)
                    .map(|row| MsgAvailabilityReason(row.id, row.template))
                    .ok_or("reason row"),
            )
        }))
    }

    fn condition_availability_reasons(&self) -> impl Serialize + '_ {
        TableRows((0..self.reasons.mapping_count()).map(|ordinal| {
            let row = self.reasons.get_mapping(ordinal).map(|row| {
                let args = TableRows(
                    row.args
                        .iter()
                        .map(|binding| Project(binding.map(|binding| reason_binding(&binding)))),
                );
                MsgConditionAvailabilityReason(row.function, row.reason, args)
            });
            Project(row.ok_or("reason mapping row"))
        }))
    }

    fn speakers(&self) -> impl Serialize + '_ {
        TableRows((0..self.blocks.speaker_count()).map(|ordinal| {
            Project(
                self.blocks
                    .speaker(SpeakerIndex::new(ordinal))
                    .map(MsgSpeaker),
            )
        }))
    }

    fn metadata(&self) -> impl Serialize + '_ {
        TableRows((0..self.metadata.len()).map(|ordinal| {
            Project(self.metadata.get(MetadataIndex::new(ordinal)).map(|row| {
                let value = match row.value {
                    MetadataValueView::Scalar(value) => MsgValue::Scalar(scalar(value)),
                    MetadataValueView::Array(values) => MsgValue::Array(TableRows(
                        values.iter().map(|value| Project(value.map(scalar))),
                    )),
                };
                MsgMetadataEntry(row.key, value, row.source_map.map(SourceMapIndex::as_u32))
            }))
        }))
    }

    fn effects(&self) -> impl Serialize + '_ {
        TableRows((0..self.effects.len()).map(|ordinal| {
            Project(self.effects.get(EffectIndex::new(ordinal)).map(|row| {
                MsgEffect(
                    row.id,
                    MsgEffectMode(row.mode),
                    row.function,
                    arguments(&row.args),
                    row.source_map.as_u32(),
                )
            }))
        }))
    }

    fn source_maps(&self) -> impl Serialize + '_ {
        TableRows((0..self.source_map.len()).map(|ordinal| {
            Project(
                self.source_map
                    .get(SourceMapIndex::new(ordinal))
                    .map(|row| {
                        MsgSourceMapEntry(
                            row.source_file.as_u32(),
                            MsgSourceSpan(row.file, row.start, row.end),
                        )
                    }),
            )
        }))
    }

    fn block_lookup(&self) -> impl Serialize + '_ {
        lookups(&self.blocks.block_lookup)
    }
    fn line_lookup(&self) -> impl Serialize + '_ {
        lookups(self.text.line_lookup())
    }
    fn choice_lookup(&self) -> impl Serialize + '_ {
        lookups(self.text.choice_lookup())
    }
}

fn reason_binding<'a>(binding: &BindingView<'a>) -> MsgAvailabilityReasonArgBinding<'a> {
    let value = match binding.value {
        ReasonValueView::ConditionArg(index) => MsgAvailabilityReasonArgValue::ConditionArg(index),
        ReasonValueView::Literal(value) => MsgAvailabilityReasonArgValue::Literal(scalar(value)),
    };
    MsgAvailabilityReasonArgBinding(binding.name, value)
}
