use std::ops::Range;

use crate::compiled::{
    BlockIndex, CompiledDivertTarget, MatchArmIndex, StatementIndex, StatementRange,
};

use super::super::condition::{Conditions, RootView};
use super::super::strings::StringBudget;
use super::super::word;
use super::row::ARM_PREFIX_OFFSET;
use super::{
    Pattern, ReferencedCounts, Result, StatementError, StatementKind, StatementOwner, StatementRows,
};

impl StatementRows<'_> {
    pub(super) fn validate(
        &self,
        counts: ReferencedCounts,
        block_range: &impl Fn(BlockIndex) -> Option<StatementRange>,
        conditions: &Conditions<'_>,
        mut next_root: u32,
        remaining: &mut StringBudget,
    ) -> Result<()> {
        let mut claims = Claims::default();
        let owned_arms = self.validate_arms(counts, &mut claims, remaining)?;
        for index in 0..counts.blocks {
            super::visit_owner();
            let range = block_range(BlockIndex::new(index)).ok_or(StatementError::Owner)?;
            self.claim_statements(&mut claims, range, None)?;
        }
        for ordinal in 0..self.statement_count() {
            super::visit_owner();
            let index = StatementIndex::new(ordinal);
            let row = self.statement(index)?;
            check_index(row.source_map.as_u32(), counts.source_maps)?;
            match row.kind {
                StatementKind::Line(line) => check_index(line.as_u32(), counts.lines)?,
                StatementKind::Prompt { line, choices } => {
                    if let Some(line) = line {
                        check_index(line.as_u32(), counts.lines)?;
                    }
                    if choices.is_empty() {
                        return Err(StatementError::Prompt);
                    }
                    checked_range(choices.start.as_u32(), choices.len, counts.choices)?;
                }
                StatementKind::Divert(CompiledDivertTarget::Block(block)) => {
                    check_index(block.as_u32(), counts.blocks)?
                }
                StatementKind::Effect(effect) => check_index(effect.as_u32(), counts.effects)?,
                StatementKind::If {
                    root,
                    then_statements,
                    else_statements,
                } => {
                    advance_root(conditions, root, &mut next_root, true)?;
                    self.claim_statements(&mut claims, then_statements, Some(index))?;
                    self.claim_statements(&mut claims, else_statements, Some(index))?;
                }
                StatementKind::Match { root, arms } => {
                    advance_root(conditions, root, &mut next_root, false)?;
                    let range = checked_range(arms.start.as_u32(), arms.len, self.arm_count())?;
                    if !range.is_empty() {
                        let count = self
                            .nonempty_arms_before(range.end)?
                            .checked_sub(self.nonempty_arms_before(range.start)?)
                            .ok_or(StatementError::ArmPrefix)?;
                        add_claims(&mut claims.arms, count, owned_arms)?;
                    }
                }
                StatementKind::End | StatementKind::Divert(CompiledDivertTarget::End) => {}
            }
        }
        if next_root != conditions.len() {
            return Err(StatementError::Root);
        }
        // Every nonempty reverse link contributes one valid claim. Equal totals
        // rule out additional claims for any nonempty arm.
        if claims.arms != owned_arms {
            return Err(StatementError::Owner);
        }
        self.validate_statement_owners(counts, block_range, claims.statements)
    }

    fn claim_statements(
        &self,
        claims: &mut Claims,
        range: StatementRange,
        parent: Option<StatementIndex>,
    ) -> Result<()> {
        statement_range(range, self.statement_count(), parent)?;
        add_claims(&mut claims.statements, range.len, self.statement_count())
    }

    fn validate_arms(
        &self,
        counts: ReferencedCounts,
        claims: &mut Claims,
        remaining: &mut StringBudget,
    ) -> Result<u32> {
        let mut nonempty = 0u32;
        let mut owned = 0;
        for ordinal in 0..self.arm_count() {
            super::visit_owner();
            let row = self.arm(MatchArmIndex::new(ordinal))?;
            if let Pattern::Variant(value) = row.pattern {
                remaining
                    .charge(value)
                    .ok_or(StatementError::StringBudget)?;
            }
            check_index(row.source_map.as_u32(), counts.source_maps)?;
            let empty = row.statements.is_empty();
            nonempty = nonempty
                .checked_add(u32::from(!empty))
                .ok_or(StatementError::ArmPrefix)?;
            if self.nonempty_arms_before(ordinal + 1)? != nonempty {
                return Err(StatementError::ArmPrefix);
            }
            if let Some(owner) = row.owner {
                if empty {
                    return Err(StatementError::Owner);
                }
                let StatementKind::Match { arms, .. } = self.owner_kind(owner)? else {
                    return Err(StatementError::Owner);
                };
                if !contains(arms.start.as_u32(), arms.len, ordinal) {
                    return Err(StatementError::Owner);
                }
                self.claim_statements(claims, row.statements, Some(owner))?;
                owned += 1;
            } else {
                statement_range(row.statements, self.statement_count(), None)?;
            }
        }
        Ok(owned)
    }

    fn nonempty_arms_before(&self, boundary: u32) -> Result<u32> {
        super::visit_owner();
        let Some(previous) = boundary.checked_sub(1) else {
            return Ok(0);
        };
        let row = self.arms.row(previous).ok_or(StatementError::Range)?;
        word(row, ARM_PREFIX_OFFSET).ok_or(StatementError::Table)
    }

    fn validate_statement_owners(
        &self,
        counts: ReferencedCounts,
        block_range: &impl Fn(BlockIndex) -> Option<StatementRange>,
        claimed: u32,
    ) -> Result<()> {
        let mut owned = 0;
        for ordinal in 0..self.statement_count() {
            super::visit_owner();
            let row = self.statement(StatementIndex::new(ordinal))?;
            let range = match row.owner {
                StatementOwner::Unowned => continue,
                StatementOwner::Block(block) if block.as_u32() < counts.blocks => {
                    block_range(block).ok_or(StatementError::Owner)?
                }
                StatementOwner::IfThen(parent) => {
                    let StatementKind::If {
                        then_statements, ..
                    } = self.owner_kind(parent)?
                    else {
                        return Err(StatementError::Owner);
                    };
                    then_statements
                }
                StatementOwner::IfElse(parent) => {
                    let StatementKind::If {
                        else_statements, ..
                    } = self.owner_kind(parent)?
                    else {
                        return Err(StatementError::Owner);
                    };
                    else_statements
                }
                StatementOwner::MatchArm(arm) if arm.as_u32() < self.arm_count() => {
                    let arm = self.arm(arm)?;
                    if arm.owner.is_none() {
                        return Err(StatementError::Owner);
                    }
                    arm.statements
                }
                _ => return Err(StatementError::Owner),
            };
            if !contains(range.start.as_u32(), range.len, ordinal) {
                return Err(StatementError::Owner);
            }
            owned += 1;
        }
        if owned != claimed {
            return Err(StatementError::Owner);
        }
        Ok(())
    }

    fn owner_kind(&self, index: StatementIndex) -> Result<StatementKind> {
        if index.as_u32() >= self.statement_count() {
            return Err(StatementError::Owner);
        }
        Ok(self.statement(index)?.kind)
    }
}

#[derive(Default)]
struct Claims {
    statements: u32,
    arms: u32,
}

fn add_claims(total: &mut u32, len: u32, limit: u32) -> Result<()> {
    *total = total
        .checked_add(len)
        .filter(|&end| end <= limit)
        .ok_or(StatementError::Owner)?;
    Ok(())
}

fn advance_root(
    conditions: &Conditions<'_>,
    root: u32,
    next: &mut u32,
    expression: bool,
) -> Result<()> {
    if root != *next {
        return Err(StatementError::Root);
    }
    match (expression, conditions.root(root)) {
        (true, Ok(RootView::Expression(_))) | (false, Ok(RootView::DirectCall(_))) => {
            *next = next.checked_add(1).ok_or(StatementError::Root)?;
            Ok(())
        }
        _ => Err(StatementError::Root),
    }
}

fn contains(start: u32, len: u32, ordinal: u32) -> bool {
    ordinal
        .checked_sub(start)
        .is_some_and(|offset| offset < len)
}

pub(super) fn check_index(index: u32, count: u32) -> Result<()> {
    if index >= count {
        return Err(StatementError::Index);
    }
    Ok(())
}

pub(super) fn checked_range(start: u32, len: u32, count: u32) -> Result<Range<u32>> {
    super::super::checked_range(start, len, count).ok_or(StatementError::Range)
}

pub(super) fn statement_range(
    range: StatementRange,
    count: u32,
    parent: Option<StatementIndex>,
) -> Result<Range<u32>> {
    let range = checked_range(range.start.as_u32(), range.len, count)?;
    if !range.is_empty() && parent.is_some_and(|parent| range.start <= parent.as_u32()) {
        return Err(StatementError::Owner);
    }
    Ok(range)
}
