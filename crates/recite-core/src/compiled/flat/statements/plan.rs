use crate::compiled::{
    BlockIndex, CompiledDialogue, CompiledStatementKind, MatchArmIndex, StatementIndex,
    StatementRange,
};

use super::super::{EnvelopeError, index, wire_size};
use super::ownership::{checked_range, statement_range};
use super::{Result, StatementError, StatementOwner};

pub(super) struct Owners {
    pub(super) statements: Vec<StatementOwner>,
    pub(super) arms: Vec<Option<StatementIndex>>,
}

impl Owners {
    pub(super) fn plan(dialogue: &CompiledDialogue) -> Result<Self> {
        let statement_count = wire_size(dialogue.statements.len())?;
        let (arms, shared_empty) = plan_arms(dialogue, statement_count)?;
        let mut statements = filled(dialogue.statements.len(), StatementOwner::Unowned)?;
        for (ordinal, block) in (0..).zip(&dialogue.blocks) {
            claim(
                &mut statements,
                block.statements,
                StatementOwner::Block(BlockIndex::new(ordinal)),
                None,
            )?;
        }
        for (ordinal, statement) in (0..).zip(&dialogue.statements) {
            super::tests::visit_owner();
            if let CompiledStatementKind::If {
                then_statements,
                else_statements,
                ..
            } = statement.kind
            {
                let parent = StatementIndex::new(ordinal);
                claim(
                    &mut statements,
                    then_statements,
                    StatementOwner::IfThen(parent),
                    Some(parent),
                )?;
                claim(
                    &mut statements,
                    else_statements,
                    StatementOwner::IfElse(parent),
                    Some(parent),
                )?;
            }
        }
        for (ordinal, (arm, owner)) in (0..).zip(dialogue.match_arms.iter().zip(&arms)) {
            let Some(owner) = owner else { continue };
            claim(
                &mut statements,
                arm.statements,
                StatementOwner::MatchArm(MatchArmIndex::new(ordinal)),
                Some(*owner),
            )?;
        }
        if shared_empty {
            return Err(StatementError::SharedEmptyArms);
        }
        Ok(Self { statements, arms })
    }
}

fn claim(
    owners: &mut [StatementOwner],
    range: StatementRange,
    owner: StatementOwner,
    parent: Option<StatementIndex>,
) -> Result<()> {
    let range = statement_range(range, wire_size(owners.len())?, parent)?;
    for slot in &mut owners[index(range.start)?..index(range.end)?] {
        super::tests::visit_owner();
        if *slot != StatementOwner::Unowned {
            return Err(StatementError::Owner);
        }
        *slot = owner;
    }
    Ok(())
}

#[derive(Clone, Copy, Default)]
struct Event {
    count: i64,
    owners: u32,
}

impl Event {
    fn apply(&mut self, count: i64, owner: u32) -> Result<()> {
        self.count = self.count.checked_add(count).ok_or(StatementError::Owner)?;
        self.owners ^= owner;
        Ok(())
    }
}

fn plan_arms(
    dialogue: &CompiledDialogue,
    statement_count: u32,
) -> Result<(Vec<Option<StatementIndex>>, bool)> {
    let arm_count = wire_size(dialogue.match_arms.len())?;
    let event_count = dialogue
        .match_arms
        .len()
        .checked_add(1)
        .ok_or(EnvelopeError::Size)?;
    let mut events = filled(event_count, Event::default())?;
    for (ordinal, statement) in (0..).zip(&dialogue.statements) {
        super::tests::visit_owner();
        if let CompiledStatementKind::Match { arms, .. } = statement.kind {
            let range = checked_range(arms.start.as_u32(), arms.len, arm_count)?;
            events[index(range.start)?].apply(1, ordinal)?;
            events[index(range.end)?].apply(-1, ordinal)?;
        }
    }

    // At depth one, XOR recovers the sole match index without scanning its interval.
    let mut active = Event::default();
    let mut owners = filled(dialogue.match_arms.len(), None)?;
    let mut shared_empty = false;
    for ((arm, event), owner) in dialogue.match_arms.iter().zip(events).zip(&mut owners) {
        super::tests::visit_owner();
        active.apply(event.count, event.owners)?;
        match active.count {
            0 => {}
            1 => *owner = Some(StatementIndex::new(active.owners)),
            _ if arm.statements.is_empty() => shared_empty = true,
            _ => return Err(StatementError::Owner),
        }
        statement_range(arm.statements, statement_count, *owner)?;
    }
    Ok((owners, shared_empty))
}

pub(super) fn filled<T: Copy>(len: usize, value: T) -> Result<Vec<T>> {
    let mut result = Vec::new();
    result
        .try_reserve_exact(len)
        .map_err(|_| EnvelopeError::Allocation)?;
    result.resize(len, value);
    Ok(result)
}
