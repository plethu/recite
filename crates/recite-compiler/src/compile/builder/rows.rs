use recite_core::{
    ScalarValue, SourceLineIndex, SourcePosition, SourceSpan, SpeakerId, Value,
    ast::{
        Choice, DivertTarget, Effect, Line, MatchArm, SourceMetadata, SourceMetadataScalar,
        SourceMetadataValue,
    },
    compiled::{
        BlockIndex, BlockLookupEntry, BlockLookupTable, ChoiceIndex, ChoiceLookupEntry,
        ChoiceLookupTable, ChoiceRange, CompiledChoice, CompiledDivertTarget, CompiledEffect,
        CompiledInterpolationMode, CompiledLine, CompiledMatchArm, CompiledMetadataEntry,
        CompiledSourceMapEntry, CompiledSpeaker, EffectIndex, LineIndex, LineLookupEntry,
        LineLookupTable, MatchArmIndex, MatchArmRange, MetadataIndex, MetadataRange,
        SourceFileIndex, SourceMapIndex, SpeakerIndex,
    },
    decode_interpolation_text,
};

use super::AssetBuilder;
use crate::compile::CompileError;
use crate::compile::convert::{
    compile_arguments, compile_choice_echo, compile_condition_expression,
    compile_interpolation_bindings, compile_match_pattern, effect_id_for, required_choice_id,
    required_line_id,
};
use crate::compile::table::{increment_u32_len, usize_to_u32};

impl AssetBuilder<'_> {
    pub(super) fn compile_line_row(&mut self, line: &Line) -> Result<LineIndex, CompileError> {
        let index = LineIndex::new(usize_to_u32("lines", self.lines.len())?);
        let speaker = line
            .speaker
            .as_ref()
            .map(|speaker| self.intern_speaker(speaker))
            .transpose()?;
        let metadata = self.compile_metadata(&line.metadata)?;
        let source_map = self.push_source_map(&line.span)?;
        let id = required_line_id(line)?;

        self.lines.push(CompiledLine {
            id,
            source_text: decode_interpolation_text(&line.source_text.text),
            plural_source_text: line
                .plural_source_text
                .as_ref()
                .map(|text| decode_interpolation_text(&text.text)),
            authored_source_text: line.source_text.text.clone(),
            authored_plural_source_text: line
                .plural_source_text
                .as_ref()
                .map(|text| text.text.clone()),
            interpolation_bindings: compile_interpolation_bindings(
                &line.interpolation_bindings(self.schema),
            ),
            interpolation_mode: CompiledInterpolationMode::Current,
            speaker,
            metadata,
            source_map,
        });

        Ok(index)
    }

    pub(super) fn compile_choices<'b>(
        &mut self,
        choices: impl IntoIterator<Item = &'b Choice>,
    ) -> Result<ChoiceRange, CompileError> {
        let start = ChoiceIndex::new(usize_to_u32("choices", self.choices.len())?);
        let mut len = 0_u32;
        for choice in choices {
            self.compile_choice_row(choice)?;
            len = increment_u32_len("choices", len)?;
        }

        Ok(ChoiceRange::new(start, len))
    }

    fn compile_choice_row(&mut self, choice: &Choice) -> Result<ChoiceIndex, CompileError> {
        let index = ChoiceIndex::new(usize_to_u32("choices", self.choices.len())?);
        let metadata = self.compile_metadata(&choice.metadata)?;
        let availability_requirement = choice
            .availability_requirement
            .as_ref()
            .map(|requirement| compile_condition_expression(&requirement.condition, self.schema))
            .transpose()?;
        let availability_requirement_source_text = choice
            .availability_requirement
            .as_ref()
            .and_then(|requirement| self.source_text_for_span(&requirement.span));
        let target = choice
            .target
            .as_ref()
            .ok_or_else(|| {
                CompileError::InvalidValidatedInput(
                    "validated choice is missing a compile target".to_owned(),
                )
            })
            .and_then(|target| self.compile_divert_target(&target.target))?;
        let source_map = self.push_source_map(&choice.span)?;
        let id = required_choice_id(choice)?;

        self.choices.push(CompiledChoice {
            id,
            source_text: decode_interpolation_text(&choice.source_text.text),
            authored_source_text: choice.source_text.text.clone(),
            interpolation_bindings: compile_interpolation_bindings(
                &choice.interpolation_bindings(self.schema),
            ),
            interpolation_mode: CompiledInterpolationMode::Current,
            metadata,
            availability_requirement,
            availability_requirement_source_text,
            availability_reason_override: choice
                .availability_reason_override
                .as_ref()
                .map(|reason| reason.reason_id.clone()),
            target,
            echo: compile_choice_echo(&choice.echo),
            source_map,
        });

        Ok(index)
    }

    fn source_text_for_span(&self, span: &SourceSpan) -> Option<String> {
        let document = self.source_documents.get(span.file.as_str())?;
        slice_source_span(document, span)
    }

    pub(super) fn compile_match_arms(
        &mut self,
        arms: &[MatchArm],
    ) -> Result<MatchArmRange, CompileError> {
        // Arm bodies may contain nested matches that push their own arms, so
        // compile every body before this match claims its contiguous range.
        let mut compiled = Vec::with_capacity(arms.len());
        for arm in arms {
            let statements = self.compile_statement_range(&arm.statements)?;
            let source_map = self.push_source_map(&arm.span)?;
            compiled.push(CompiledMatchArm {
                pattern: compile_match_pattern(&arm.pattern),
                statements,
                source_map,
            });
        }
        let start = MatchArmIndex::new(usize_to_u32("match arms", self.match_arms.len())?);
        let mut len = 0_u32;
        for arm in compiled {
            self.match_arms.push(arm);
            len = increment_u32_len("match arms", len)?;
        }

        Ok(MatchArmRange::new(start, len))
    }

    pub(super) fn compile_metadata(
        &mut self,
        metadata: &SourceMetadata,
    ) -> Result<MetadataRange, CompileError> {
        let start = MetadataIndex::new(usize_to_u32("metadata", self.metadata.len())?);
        let mut len = 0_u32;
        for entry in metadata {
            let source_map = entry
                .source_span
                .as_ref()
                .map(|span| self.push_source_map(span))
                .transpose()?;
            self.metadata.push(CompiledMetadataEntry {
                key: entry.key.clone(),
                value: lower_source_metadata_value(&entry.value),
                source_map,
            });
            len = increment_u32_len("metadata", len)?;
        }

        Ok(MetadataRange::new(start, len))
    }

    pub(super) fn compile_effect_row(
        &mut self,
        effect: &Effect,
    ) -> Result<EffectIndex, CompileError> {
        let index = EffectIndex::new(usize_to_u32("effects", self.effects.len())?);
        let source_map = self.push_source_map(&effect.span)?;
        let params = self
            .schema
            .and_then(|schema| schema.effects.get(&effect.function))
            .map(|definition| definition.params.as_slice());
        self.effects.push(CompiledEffect {
            id: effect_id_for(effect)?,
            mode: effect.mode,
            function: effect.function.clone(),
            args: compile_arguments(&effect.function, &effect.args, params)?,
            source_map,
        });

        Ok(index)
    }

    pub(super) fn compile_divert_target(
        &self,
        target: &DivertTarget,
    ) -> Result<CompiledDivertTarget, CompileError> {
        match target {
            DivertTarget::Block(reference) => {
                let Some(index) = self.block_indices.get(reference.block_id.as_str()) else {
                    return Err(CompileError::InvalidValidatedInput(format!(
                        "validated block reference `{}` was not indexed",
                        reference.block_id
                    )));
                };
                Ok(CompiledDivertTarget::Block(*index))
            }
            DivertTarget::End => Ok(CompiledDivertTarget::End),
        }
    }

    pub(super) fn push_source_map(
        &mut self,
        span: &SourceSpan,
    ) -> Result<SourceMapIndex, CompileError> {
        let index = SourceMapIndex::new(usize_to_u32("source maps", self.source_maps.len())?);
        let source_file = self.source_file_index(&span.file)?;
        self.source_maps.push(CompiledSourceMapEntry {
            source_file,
            span: span.clone(),
        });

        Ok(index)
    }

    pub(super) fn source_file_index(&self, path: &str) -> Result<SourceFileIndex, CompileError> {
        if let Some((current, index)) = self.current_source
            && current == path
        {
            return Ok(index);
        }
        self.source_file_indices.get(path).copied().ok_or_else(|| {
            CompileError::InvalidValidatedInput(format!(
                "validated source span referenced unindexed source file `{path}`"
            ))
        })
    }

    pub(super) fn intern_speaker(
        &mut self,
        speaker: &SpeakerId,
    ) -> Result<SpeakerIndex, CompileError> {
        if let Some(index) = self.speakers_by_id.get(speaker.as_str()) {
            return Ok(*index);
        }

        let index = SpeakerIndex::new(usize_to_u32("speakers", self.speakers.len())?);
        self.speakers_by_id
            .insert(speaker.as_str().to_owned(), index);
        self.speakers.push(CompiledSpeaker {
            id: speaker.clone(),
        });

        Ok(index)
    }

    pub(super) fn block_lookup(&self) -> Result<BlockLookupTable, CompileError> {
        let mut entries = self
            .blocks
            .iter()
            .enumerate()
            .map(|(index, block)| {
                Ok(BlockLookupEntry {
                    id: block.id.clone(),
                    index: BlockIndex::new(usize_to_u32("blocks", index)?),
                })
            })
            .collect::<Result<Vec<_>, CompileError>>()?;
        entries.sort_by(|left, right| left.id.cmp(&right.id));

        Ok(BlockLookupTable::new(entries)?)
    }

    pub(super) fn line_lookup(&self) -> Result<LineLookupTable, CompileError> {
        let mut entries = self
            .lines
            .iter()
            .enumerate()
            .map(|(index, line)| {
                Ok(LineLookupEntry {
                    id: line.id.clone(),
                    index: LineIndex::new(usize_to_u32("lines", index)?),
                })
            })
            .collect::<Result<Vec<_>, CompileError>>()?;
        entries.sort_by(|left, right| left.id.cmp(&right.id));

        Ok(LineLookupTable::new(entries)?)
    }

    pub(super) fn choice_lookup(&self) -> Result<ChoiceLookupTable, CompileError> {
        let mut entries = self
            .choices
            .iter()
            .enumerate()
            .map(|(index, choice)| {
                Ok(ChoiceLookupEntry {
                    id: choice.id.clone(),
                    index: ChoiceIndex::new(usize_to_u32("choices", index)?),
                })
            })
            .collect::<Result<Vec<_>, CompileError>>()?;
        entries.sort_by(|left, right| left.id.cmp(&right.id));

        Ok(ChoiceLookupTable::new(entries)?)
    }
}

fn slice_source_span(source: &SourceLineIndex, span: &SourceSpan) -> Option<String> {
    let start = source.byte_offset(span.start)?;
    let end = span
        .end
        .and_then(|end| byte_offset_after_position(source, end))
        .unwrap_or(start);

    if end < start {
        return None;
    }

    source.source().get(start..end).map(str::to_owned)
}

fn byte_offset_after_position(source: &SourceLineIndex, position: SourcePosition) -> Option<usize> {
    let start = source.byte_offset(position)?;
    let character = source.source().get(start..)?.chars().next()?;
    Some(start + character.len_utf8())
}

fn lower_source_metadata_value(value: &SourceMetadataValue) -> Value {
    match value {
        SourceMetadataValue::Scalar(value) => Value::Scalar(lower_source_metadata_scalar(value)),
        SourceMetadataValue::Array(values) => Value::Array(
            values
                .iter()
                .map(lower_source_metadata_scalar)
                .collect::<Vec<_>>(),
        ),
    }
}

fn lower_source_metadata_scalar(value: &SourceMetadataScalar) -> ScalarValue {
    match value {
        SourceMetadataScalar::Symbol(value) | SourceMetadataScalar::StringLiteral(value) => {
            ScalarValue::String(value.clone())
        }
        SourceMetadataScalar::Integer(value) => ScalarValue::Integer(*value),
        SourceMetadataScalar::Float(value) => ScalarValue::Float(*value),
        SourceMetadataScalar::Bool(value) => ScalarValue::Boolean(*value),
    }
}
