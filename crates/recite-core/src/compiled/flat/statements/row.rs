use crate::compiled::{
    BlockIndex, ChoiceIndex, ChoiceRange, CompiledDivertTarget, EffectIndex, LineIndex,
    MatchArmIndex, MatchArmRange, SourceMapIndex, StatementIndex, StatementRange,
};

use super::super::{strings::BodyPool, text_rows::CHOICE_TABLE};
use super::{Result, StatementError};

pub(in super::super) const STATEMENT_TABLE: usize = CHOICE_TABLE + 1;
pub(in super::super) const ARM_TABLE: usize = STATEMENT_TABLE + 1;
pub(in super::super) const WIDTHS: [u32; 2] = [36, 32];
// This count includes the arm that stores it; the prefix at boundary zero is implicit.
pub(super) const ARM_PREFIX_OFFSET: usize = 28;
pub(super) const ABSENT: u32 = u32::MAX;

pub(super) const LINE: u32 = 0;
pub(super) const PROMPT: u32 = 1;
pub(super) const DIVERT_BLOCK: u32 = 2;
pub(super) const DIVERT_END: u32 = 3;
pub(super) const IF: u32 = 4;
pub(super) const MATCH: u32 = 5;
pub(super) const EFFECT: u32 = 6;
pub(super) const END: u32 = 7;
pub(super) const WILDCARD: u32 = 0;
pub(super) const VARIANT: u32 = 1;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(in super::super) enum StatementOwner {
    Unowned,
    Block(BlockIndex),
    IfThen(StatementIndex),
    IfElse(StatementIndex),
    MatchArm(MatchArmIndex),
}

impl StatementOwner {
    pub(super) fn words(self) -> [u32; 2] {
        match self {
            Self::Unowned => [0, 0],
            Self::Block(index) => [1, index.as_u32()],
            Self::IfThen(index) => [2, index.as_u32()],
            Self::IfElse(index) => [3, index.as_u32()],
            Self::MatchArm(index) => [4, index.as_u32()],
        }
    }

    fn read(tag: u32, index: u32) -> Result<Self> {
        match tag {
            0 if index == 0 => Ok(Self::Unowned),
            1 => Ok(Self::Block(BlockIndex::new(index))),
            2 => Ok(Self::IfThen(StatementIndex::new(index))),
            3 => Ok(Self::IfElse(StatementIndex::new(index))),
            4 => Ok(Self::MatchArm(MatchArmIndex::new(index))),
            _ => Err(StatementError::Owner),
        }
    }
}

#[derive(Debug, Eq, PartialEq)]
pub(in super::super) enum StatementKind {
    Line(LineIndex),
    Prompt {
        line: Option<LineIndex>,
        choices: ChoiceRange,
    },
    Divert(CompiledDivertTarget),
    If {
        root: u32,
        then_statements: StatementRange,
        else_statements: StatementRange,
    },
    Match {
        root: u32,
        arms: MatchArmRange,
    },
    Effect(EffectIndex),
    End,
}

#[derive(Debug, Eq, PartialEq)]
pub(in super::super) struct StatementView {
    pub(in super::super) kind: StatementKind,
    pub(in super::super) source_map: SourceMapIndex,
    pub(in super::super) owner: StatementOwner,
}

#[derive(Debug, Eq, PartialEq)]
pub(in super::super) enum Pattern<'a> {
    Wildcard,
    Variant(&'a str),
}

#[derive(Debug, Eq, PartialEq)]
pub(in super::super) struct ArmView<'a> {
    pub(in super::super) pattern: Pattern<'a>,
    pub(in super::super) statements: StatementRange,
    pub(in super::super) source_map: SourceMapIndex,
    pub(in super::super) owner: Option<StatementIndex>,
}

pub(super) fn statement(row: &[u8]) -> Result<StatementView> {
    let [tag, a, b, c, d, e, source_map, owner_tag, owner_index] = words(row)?;
    let kind = match [tag, a, b, c, d, e] {
        [LINE, line, 0, 0, 0, 0] => StatementKind::Line(LineIndex::new(line)),
        [PROMPT, line, start, len, 0, 0] => StatementKind::Prompt {
            line: (line != ABSENT).then_some(LineIndex::new(line)),
            choices: ChoiceRange::new(ChoiceIndex::new(start), len),
        },
        [DIVERT_BLOCK, block, 0, 0, 0, 0] => {
            StatementKind::Divert(CompiledDivertTarget::Block(BlockIndex::new(block)))
        }
        [DIVERT_END, 0, 0, 0, 0, 0] => StatementKind::Divert(CompiledDivertTarget::End),
        [IF, root, then_start, then_len, else_start, else_len] => StatementKind::If {
            root,
            then_statements: StatementRange::new(StatementIndex::new(then_start), then_len),
            else_statements: StatementRange::new(StatementIndex::new(else_start), else_len),
        },
        [MATCH, root, start, len, 0, 0] => StatementKind::Match {
            root,
            arms: MatchArmRange::new(MatchArmIndex::new(start), len),
        },
        [EFFECT, effect, 0, 0, 0, 0] => StatementKind::Effect(EffectIndex::new(effect)),
        [END, 0, 0, 0, 0, 0] => StatementKind::End,
        _ => return Err(StatementError::Tag),
    };
    Ok(StatementView {
        kind,
        source_map: SourceMapIndex::new(source_map),
        owner: StatementOwner::read(owner_tag, owner_index)?,
    })
}

pub(super) fn arm<'a>(pool: BodyPool<'a>, row: &[u8]) -> Result<ArmView<'a>> {
    let [tag, offset, len, start, count, source_map, owner, _] = words(row)?;
    let pattern = match (tag, offset, len) {
        (WILDCARD, 0, 0) => Pattern::Wildcard,
        (VARIANT, offset, len) => {
            Pattern::Variant(pool.get(offset, len).ok_or(StatementError::String)?)
        }
        _ => return Err(StatementError::Tag),
    };
    Ok(ArmView {
        pattern,
        statements: StatementRange::new(StatementIndex::new(start), count),
        source_map: SourceMapIndex::new(source_map),
        owner: (owner != ABSENT).then_some(StatementIndex::new(owner)),
    })
}

fn words<const N: usize>(row: &[u8]) -> Result<[u32; N]> {
    let (words, tail) = row.as_chunks::<4>();
    if !tail.is_empty() {
        return Err(StatementError::Table);
    }
    let words: &[[u8; 4]; N] = words.try_into().map_err(|_| StatementError::Table)?;
    Ok(words.map(u32::from_le_bytes))
}
