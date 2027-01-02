use crate::compiled::{
    CompiledDialogue, CompiledDivertTarget, CompiledMatchPattern, CompiledStatement,
    CompiledStatementKind, LineIndex,
};

use super::super::row_writer::RowWriter;

use super::super::condition::Root;
use super::super::strings::append_body_string;
use super::super::{add_size, index, row_bytes, wire_size};
use super::ownership::{check_index, checked_range};
use super::plan::Owners;
use super::row::{
    ABSENT, DIVERT_BLOCK, DIVERT_END, EFFECT, END, IF, LINE, MATCH, PROMPT, VARIANT, WIDTHS,
    WILDCARD,
};
use super::{ReferencedCounts, Result, StatementError};

pub(in super::super) fn condition_roots(
    statements: &[CompiledStatement],
) -> impl Iterator<Item = Root<'_>> {
    statements
        .iter()
        .filter_map(|statement| match &statement.kind {
            CompiledStatementKind::If { condition, .. } => Some(Root::Expression(condition)),
            CompiledStatementKind::Match { scrutinee, .. } => Some(Root::DirectCall(scrutinee)),
            _ => None,
        })
}

pub(in super::super) fn table_byte_lengths(statements: usize, arms: usize) -> Result<[usize; 2]> {
    let [statement_width, arm_width] = WIDTHS;
    Ok([
        index(row_bytes(wire_size(statements)?, statement_width)?)?,
        index(row_bytes(wire_size(arms)?, arm_width)?)?,
    ])
}

use super::super::EnvelopeError;
#[cfg(test)]
pub(in super::super) fn encode(
    dialogue: &CompiledDialogue,
    consumed_roots: u32,
    pool: &mut String,
    pool_offset: u32,
) -> Result<[Vec<u8>; 2]> {
    super::super::row_writer::test_rows(
        table_byte_lengths(dialogue.statements.len(), dialogue.match_arms.len())?,
        |rows| encode_into(dialogue, consumed_roots, pool, pool_offset, rows),
    )
}

pub(in super::super) fn encode_into(
    dialogue: &CompiledDialogue,
    consumed_roots: u32,
    pool: &mut String,
    pool_offset: u32,
    tables: &mut [RowWriter<'_>; 2],
) -> Result<()> {
    let owners = Owners::plan(dialogue)?;
    let counts = ReferencedCounts {
        blocks: wire_size(dialogue.blocks.len())?,
        lines: wire_size(dialogue.lines.len())?,
        choices: wire_size(dialogue.choices.len())?,
        effects: wire_size(dialogue.effects.len())?,
        source_maps: wire_size(dialogue.source_maps.len())?,
    };
    let [statements, arms] = tables;
    let mut next_root = consumed_roots;
    for (statement, owner) in dialogue.statements.iter().zip(owners.statements) {
        check_index(statement.source_map.as_u32(), counts.source_maps)?;
        push(
            statements,
            statement_words(&statement.kind, counts, &mut next_root)?,
        )?;
        push(statements, [statement.source_map.as_u32()])?;
        push(statements, owner.words())?;
    }

    let initial_len = pool.len();
    let mut nonempty = 0;
    let result = dialogue
        .match_arms
        .iter()
        .zip(owners.arms)
        .try_for_each(|(arm, owner)| {
            super::visit_owner();
            nonempty = add_size(nonempty, u32::from(!arm.statements.is_empty()))?;
            check_index(arm.source_map.as_u32(), counts.source_maps)?;
            match &arm.pattern {
                CompiledMatchPattern::Wildcard => push(arms, [WILDCARD, 0, 0])?,
                CompiledMatchPattern::Variant(value) => {
                    push(arms, [VARIANT])?;
                    arms.extend_from_slice(&append_body_string(pool, pool_offset, value)?)?;
                }
            }
            push(
                arms,
                [
                    arm.statements.start.as_u32(),
                    arm.statements.len,
                    arm.source_map.as_u32(),
                    owner.map_or(ABSENT, |owner| owner.as_u32()),
                    nonempty,
                ],
            )?;
            Ok::<_, StatementError>(())
        });
    if result.is_err() {
        pool.truncate(initial_len);
    }
    result?;
    Ok(())
}

fn statement_words(
    kind: &CompiledStatementKind,
    counts: ReferencedCounts,
    next: &mut u32,
) -> Result<[u32; 6]> {
    Ok(match kind {
        CompiledStatementKind::Line(line) => [
            LINE,
            checked_index(line.as_u32(), counts.lines)?,
            0,
            0,
            0,
            0,
        ],
        CompiledStatementKind::Prompt { line, choices } => {
            let line = match line.map(LineIndex::as_u32) {
                Some(ABSENT) => return Err(StatementError::Index),
                Some(line) => checked_index(line, counts.lines)?,
                None => ABSENT,
            };
            if choices.is_empty() {
                return Err(StatementError::Prompt);
            }
            checked_range(choices.start.as_u32(), choices.len, counts.choices)?;
            [PROMPT, line, choices.start.as_u32(), choices.len, 0, 0]
        }
        CompiledStatementKind::Divert(CompiledDivertTarget::Block(block)) => [
            DIVERT_BLOCK,
            checked_index(block.as_u32(), counts.blocks)?,
            0,
            0,
            0,
            0,
        ],
        CompiledStatementKind::Divert(CompiledDivertTarget::End) => [DIVERT_END, 0, 0, 0, 0, 0],
        CompiledStatementKind::If {
            then_statements,
            else_statements,
            ..
        } => [
            IF,
            take_root(next)?,
            then_statements.start.as_u32(),
            then_statements.len,
            else_statements.start.as_u32(),
            else_statements.len,
        ],
        CompiledStatementKind::Match { arms, .. } => {
            [MATCH, take_root(next)?, arms.start.as_u32(), arms.len, 0, 0]
        }
        CompiledStatementKind::Effect(effect) => [
            EFFECT,
            checked_index(effect.as_u32(), counts.effects)?,
            0,
            0,
            0,
            0,
        ],
        CompiledStatementKind::End => [END, 0, 0, 0, 0, 0],
    })
}

fn checked_index(index: u32, count: u32) -> Result<u32> {
    check_index(index, count)?;
    Ok(index)
}

fn take_root(next: &mut u32) -> Result<u32> {
    let root = *next;
    *next = add_size(root, 1)?;
    Ok(root)
}

fn push<const N: usize>(
    table: &mut RowWriter<'_>,
    words: [u32; N],
) -> std::result::Result<(), EnvelopeError> {
    for word in words {
        table.extend_from_slice(&word.to_le_bytes())?;
    }
    Ok(())
}
