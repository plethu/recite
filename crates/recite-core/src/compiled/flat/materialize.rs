use crate::compiled::{
    BlockIndex, BlockLookupEntry, BlockLookupTable, ChoiceIndex, ChoiceLookupEntry,
    ChoiceLookupTable, CompiledAssetHeader, CompiledBlock, CompiledDialoguePayload, CompiledEffect,
    CompiledMetadataEntry, CompiledSourceFile, CompiledSourceMapEntry, CompiledSpeaker,
    ContentFingerprint, EffectIndex, FingerprintAlgorithm, FingerprintDigest, LineIndex,
    LineLookupEntry, LineLookupTable, MetadataIndex, SchemaFingerprint, SourceFileIndex,
    SourceMapIndex, SpeakerIndex,
};
use crate::{ScalarValue, SourceSpan, Value};

use super::{
    FlatAssetError, FlatDialogue, index,
    lookup::Lookup,
    views::{DialogueRef, MetadataValueView, ScalarView, SchemaFingerprintView},
};

mod control;
mod text;

#[cfg(test)]
mod tests;

pub(super) fn payload(asset: &FlatDialogue<'_>) -> Result<CompiledDialoguePayload, FlatAssetError> {
    let dialogue = DialogueRef::from(asset);
    let scene = &asset.scene;
    let header = dialogue.header();
    let schema_fingerprint = match header.schema_fingerprint {
        SchemaFingerprintView::NoSchema => SchemaFingerprint::NoSchema,
        SchemaFingerprintView::Fingerprint { algorithm, digest } => {
            SchemaFingerprint::Fingerprint(fingerprint(algorithm, digest)?)
        }
    };
    Ok(CompiledDialoguePayload {
        header: CompiledAssetHeader {
            format_version: header.format_version,
            compiler_compatibility_version: header.compiler_compatibility_version,
            primary_encoding: header.primary_encoding,
            inspection_encoding: header.inspection_encoding,
            compiler_version: typed(crate::compiled::CompilerVersion::new(
                header.compiler_version,
            ))?,
            asset_id: typed(crate::compiled::CompiledAssetId::new(header.asset_id))?,
            source_map_id: typed(crate::compiled::SourceMapId::new(header.source_map_id))?,
            schema_fingerprint,
        },
        default_block: header.default_block,
        sources: rows(scene.source_map.sources().len(), |ordinal| {
            let source = typed(dialogue.source(SourceFileIndex::new(ordinal)))?;
            Ok(CompiledSourceFile {
                path: source.path.into(),
                fingerprint: fingerprint(source.algorithm, source.digest)?,
            })
        })?,
        blocks: rows(scene.blocks.block_count(), |ordinal| {
            let block = typed(dialogue.block(BlockIndex::new(ordinal)))?;
            Ok(CompiledBlock {
                id: typed(block.id.try_into())?,
                source_file: block.source_file,
                statements: block.statements,
                metadata: block.metadata,
                default_speaker: block.default_speaker,
                source_map: block.source_map,
            })
        })?,
        statements: control::statements(dialogue, scene.statements.statement_count())?,
        match_arms: control::match_arms(dialogue, scene.statements.arm_count())?,
        lines: text::lines(dialogue, scene.text.counts().lines)?,
        choices: text::choices(dialogue, scene.text.counts().choices)?,
        availability_reasons: text::reasons(scene)?,
        condition_availability_reasons: text::mappings(scene)?,
        speakers: rows(scene.blocks.speaker_count(), |ordinal| {
            let id = typed(dialogue.speaker(SpeakerIndex::new(ordinal)))?;
            Ok(CompiledSpeaker {
                id: typed(id.try_into())?,
            })
        })?,
        metadata: rows(scene.metadata.len(), |ordinal| {
            let entry = typed(dialogue.metadata_entry(MetadataIndex::new(ordinal)))?;
            let value = match entry.value {
                MetadataValueView::Scalar(value) => Value::Scalar(scalar(value)),
                MetadataValueView::Array(values) => Value::Array(
                    values
                        .iter()
                        .map(|value| typed(value).map(scalar))
                        .collect::<Result<_, _>>()?,
                ),
            };
            Ok(CompiledMetadataEntry {
                key: entry.key.into(),
                value,
                source_map: entry.source_map,
            })
        })?,
        effects: rows(scene.effects.len(), |ordinal| {
            let effect = typed(dialogue.effect(EffectIndex::new(ordinal)))?;
            Ok(CompiledEffect {
                id: typed(effect.id.try_into())?,
                mode: effect.mode,
                function: effect.function.into(),
                args: control::arguments(effect.args)?,
                source_map: effect.source_map,
            })
        })?,
        source_maps: rows(scene.source_map.len(), |ordinal| {
            let source = typed(dialogue.source_span(SourceMapIndex::new(ordinal)))?;
            Ok(CompiledSourceMapEntry {
                source_file: source.source_file,
                span: SourceSpan::new(source.file, source.start, source.end),
            })
        })?,
        block_lookup: typed(BlockLookupTable::new(lookup_entries(
            &scene.blocks.block_lookup,
            |id, ordinal| {
                Ok(BlockLookupEntry {
                    id: typed(id.try_into())?,
                    index: BlockIndex::new(ordinal),
                })
            },
        )?))?,
        line_lookup: typed(LineLookupTable::new(lookup_entries(
            scene.text.line_lookup(),
            |id, ordinal| {
                Ok(LineLookupEntry {
                    id: typed(id.try_into())?,
                    index: LineIndex::new(ordinal),
                })
            },
        )?))?,
        choice_lookup: typed(ChoiceLookupTable::new(lookup_entries(
            scene.text.choice_lookup(),
            |id, ordinal| {
                Ok(ChoiceLookupEntry {
                    id: typed(id.try_into())?,
                    index: ChoiceIndex::new(ordinal),
                })
            },
        )?))?,
    })
}

fn fingerprint(algorithm: &str, digest: &[u8]) -> Result<ContentFingerprint, FlatAssetError> {
    typed(ContentFingerprint::new(
        typed(FingerprintAlgorithm::new(algorithm))?,
        typed(FingerprintDigest::new(digest))?,
    ))
}

fn lookup_entries<T>(
    lookup: &Lookup<'_>,
    project: impl Fn(&str, u32) -> Result<T, FlatAssetError>,
) -> Result<Vec<T>, FlatAssetError> {
    rows(lookup.len(), |ordinal| {
        let (id, target) = typed(lookup.entry(ordinal))?;
        project(id, target)
    })
}

fn rows<T>(
    count: u32,
    project: impl Fn(u32) -> Result<T, FlatAssetError>,
) -> Result<Vec<T>, FlatAssetError> {
    let mut result = Vec::new();
    result
        .try_reserve_exact(typed(index(count))?)
        .map_err(|_| FlatAssetError::MaterializeAllocation)?;
    for ordinal in 0..count {
        result.push(project(ordinal)?);
    }
    Ok(result)
}

fn typed<T, E: std::fmt::Debug>(result: Result<T, E>) -> Result<T, FlatAssetError> {
    result.map_err(FlatAssetError::corrupt)
}

fn present<T>(value: Option<T>, row: &'static str) -> Result<T, FlatAssetError> {
    value.ok_or_else(|| FlatAssetError::corrupt(row))
}

fn scalar(value: ScalarView<'_>) -> ScalarValue {
    match value {
        ScalarView::String(value) => ScalarValue::String(value.into()),
        ScalarView::Integer(value) => ScalarValue::Integer(value),
        ScalarView::Float(value) => ScalarValue::Float(value),
        ScalarView::Boolean(value) => ScalarValue::Boolean(value),
    }
}
