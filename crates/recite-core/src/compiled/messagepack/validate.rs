use super::{CompiledAssetDecodeError, malformed};
use crate::compiled::{
    CompiledDialogue, CompiledStatementKind, MetadataIndex, StatementIndex, StatementRange,
};

mod rows;
mod semantics;
mod tables;
use rows::{validate_choices, validate_lines};
use semantics::{
    validate_choice_echo, validate_condition, validate_divert, validate_effect, validate_non_empty,
    validate_reason_template, validate_reason_value, validate_span, validate_statement,
    validate_value,
};
use tables::{
    ensure_availability_reason, ensure_index, ensure_range, ensure_unique_strings,
    validate_disjoint_lookup_ids, validate_lookup_entries,
};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) enum ValidationMode {
    Decoded,
    Canonical,
}

pub(super) fn validate_dialogue(
    dialogue: &CompiledDialogue,
    mode: ValidationMode,
) -> Result<(), CompiledAssetDecodeError> {
    let block_len = dialogue.blocks.len();
    ensure_index("default block", block_len, dialogue.default_block.as_u32())?;

    for (index, source) in dialogue.sources.iter().enumerate() {
        if source.path.is_empty() {
            return Err(malformed(format!(
                "source file {index} path must not be empty"
            )));
        }
    }
    ensure_unique_strings(
        "source file path",
        dialogue.sources.iter().map(|source| source.path.as_str()),
    )?;

    for block in &dialogue.blocks {
        ensure_index(
            "block source file",
            dialogue.sources.len(),
            block.source_file.as_u32(),
        )?;
        ensure_range(
            "block statements",
            dialogue.statements.len(),
            block.statements,
            StatementIndex::as_u32,
        )?;
        ensure_range(
            "block metadata",
            dialogue.metadata.len(),
            block.metadata,
            MetadataIndex::as_u32,
        )?;
        if let Some(speaker) = block.default_speaker {
            ensure_index(
                "block default speaker",
                dialogue.speakers.len(),
                speaker.as_u32(),
            )?;
        }
        ensure_index(
            "block source map",
            dialogue.source_maps.len(),
            block.source_map.as_u32(),
        )?;
    }

    for statement in &dialogue.statements {
        validate_statement(dialogue, statement)?;
    }
    for arm in &dialogue.match_arms {
        ensure_range(
            "match arm statements",
            dialogue.statements.len(),
            arm.statements,
            StatementIndex::as_u32,
        )?;
        ensure_index(
            "match arm source map",
            dialogue.source_maps.len(),
            arm.source_map.as_u32(),
        )?;
    }
    validate_statement_tree(dialogue)?;
    validate_lines(dialogue, mode)?;
    validate_choices(dialogue, mode)?;
    for metadata in &dialogue.metadata {
        validate_non_empty("metadata key", &metadata.key)?;
        validate_value(&metadata.value)?;
        if let Some(source_map) = metadata.source_map {
            ensure_index(
                "metadata source map",
                dialogue.source_maps.len(),
                source_map.as_u32(),
            )?;
        }
    }
    for effect in &dialogue.effects {
        ensure_index(
            "effect source map",
            dialogue.source_maps.len(),
            effect.source_map.as_u32(),
        )?;
        validate_effect(&effect.function, &effect.args)?;
    }
    ensure_unique_strings(
        "effect id",
        dialogue.effects.iter().map(|effect| effect.id.as_str()),
    )?;
    ensure_unique_strings(
        "availability reason id",
        dialogue
            .availability_reasons
            .iter()
            .map(|reason| reason.id.as_str()),
    )?;
    for reason in &dialogue.availability_reasons {
        validate_reason_template(reason.id.as_str(), &reason.template)?;
    }
    ensure_unique_strings(
        "condition availability reason function",
        dialogue
            .condition_availability_reasons
            .iter()
            .map(|mapping| mapping.function.as_str()),
    )?;
    for mapping in &dialogue.condition_availability_reasons {
        validate_non_empty("condition availability reason function", &mapping.function)?;
        ensure_availability_reason(
            dialogue,
            "condition availability reason mapping",
            mapping.reason.as_str(),
        )?;
        for argument in &mapping.args {
            validate_non_empty("availability reason argument name", &argument.name)?;
            validate_reason_value(&argument.value)?;
        }
    }
    for source_map in &dialogue.source_maps {
        validate_span(&source_map.span)?;
        ensure_index(
            "source map source file",
            dialogue.sources.len(),
            source_map.source_file.as_u32(),
        )?;
        let source = &dialogue.sources[source_map.source_file.as_u32() as usize];
        if source.path != source_map.span.file {
            return Err(malformed(format!(
                "source map span file `{}` does not match source file `{}`",
                source_map.span.file, source.path
            )));
        }
    }
    validate_lookup_entries(
        "block lookup",
        &dialogue.blocks,
        |block| block.id.as_str(),
        dialogue
            .block_lookup
            .as_slice()
            .iter()
            .map(|entry| (entry.id.as_str(), entry.index.as_u32())),
    )?;
    validate_lookup_entries(
        "line lookup",
        &dialogue.lines,
        |line| line.id.as_str(),
        dialogue
            .line_lookup
            .as_slice()
            .iter()
            .map(|entry| (entry.id.as_str(), entry.index.as_u32())),
    )?;
    validate_lookup_entries(
        "choice lookup",
        &dialogue.choices,
        |choice| choice.id.as_str(),
        dialogue
            .choice_lookup
            .as_slice()
            .iter()
            .map(|entry| (entry.id.as_str(), entry.index.as_u32())),
    )?;
    validate_disjoint_lookup_ids(&dialogue.line_lookup, &dialogue.choice_lookup)?;

    Ok(())
}

/// Statement ranges must form the tree the compiler lays out: each statement
/// belongs to at most one block or nested range, and nested ranges follow the
/// statement that owns them. Walkers recurse through nested ranges, so a cycle
/// would never terminate and a shared range would be visited repeatedly.
/// Expects every range to be in bounds already.
fn validate_statement_tree(dialogue: &CompiledDialogue) -> Result<(), CompiledAssetDecodeError> {
    let mut owned = vec![false; dialogue.statements.len()];
    let mut claim = |parent: Option<StatementIndex>, range: StatementRange| {
        let start = range.start.as_u32() as usize;
        if let Some(parent) = parent.filter(|&parent| !range.is_empty() && range.start <= parent) {
            return Err(malformed(format!(
                "statement {} owns a nested statement range that does not follow it",
                parent.as_u32()
            )));
        }
        let end = start + range.len as usize;
        for (offset, owned) in owned[start..end].iter_mut().enumerate() {
            if std::mem::replace(owned, true) {
                return Err(malformed(format!(
                    "statement {} belongs to more than one statement range",
                    start + offset
                )));
            }
        }
        Ok(())
    };
    for block in &dialogue.blocks {
        claim(None, block.statements)?;
    }
    for (index, statement) in (0..).zip(&dialogue.statements) {
        let parent = StatementIndex::new(index);
        match &statement.kind {
            CompiledStatementKind::If {
                then_statements,
                else_statements,
                ..
            } => {
                claim(Some(parent), *then_statements)?;
                claim(Some(parent), *else_statements)?;
            }
            CompiledStatementKind::Match { arms, .. } => {
                let start = arms.start.as_u32() as usize;
                for arm in &dialogue.match_arms[start..start + arms.len as usize] {
                    claim(Some(parent), arm.statements)?;
                }
            }
            _ => {}
        }
    }
    Ok(())
}
