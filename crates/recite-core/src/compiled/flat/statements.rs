use crate::compiled::{BlockIndex, MatchArmIndex, StatementIndex, StatementRange};

use super::condition::Conditions;
use super::strings::BodyPool;
use super::{Envelope, EnvelopeError, Table};

mod encode;
mod ownership;
mod plan;
mod row;
#[cfg(test)]
mod tests;

pub(super) use encode::{condition_roots, encode, table_byte_lengths};
pub(super) use row::{
    ARM_TABLE, ArmView, Pattern, STATEMENT_TABLE, StatementKind, StatementOwner, StatementView,
    WIDTHS,
};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) enum StatementError {
    Table,
    Tag,
    Index,
    Range,
    Prompt,
    Root,
    Owner,
    String,
    StringBudget,
    SharedEmptyArms,
    Envelope(EnvelopeError),
}

impl From<EnvelopeError> for StatementError {
    fn from(error: EnvelopeError) -> Self {
        Self::Envelope(error)
    }
}

type Result<T> = std::result::Result<T, StatementError>;

#[derive(Clone, Copy)]
pub(super) struct ReferencedCounts {
    pub(super) blocks: u32,
    pub(super) lines: u32,
    pub(super) choices: u32,
    pub(super) effects: u32,
    pub(super) source_maps: u32,
}

#[derive(Debug)]
pub(super) struct StatementRows<'a> {
    statements: Table<'a>,
    arms: Table<'a>,
    pool: BodyPool<'a>,
}

impl<'a> StatementRows<'a> {
    pub(super) fn read(
        envelope: &Envelope<'a>,
        counts: ReferencedCounts,
        block_range: impl Fn(BlockIndex) -> Option<StatementRange>,
        conditions: &Conditions<'a>,
        consumed_roots: u32,
        remaining: &mut usize,
    ) -> Result<Self> {
        let statements = envelope
            .table(STATEMENT_TABLE)
            .ok_or(StatementError::Table)?;
        let arms = envelope.table(ARM_TABLE).ok_or(StatementError::Table)?;
        if [statements.row_width, arms.row_width] != WIDTHS {
            return Err(StatementError::Table);
        }
        let rows = Self {
            statements,
            arms,
            pool: envelope.body_pool(),
        };
        let mut budget = *remaining;
        rows.validate(
            counts,
            &block_range,
            conditions,
            consumed_roots,
            &mut budget,
        )?;
        *remaining = budget;
        Ok(rows)
    }

    pub(super) fn statement_count(&self) -> u32 {
        self.statements.row_count
    }

    pub(super) fn arm_count(&self) -> u32 {
        self.arms.row_count
    }

    pub(super) fn statement(&self, index: StatementIndex) -> Result<StatementView> {
        row::statement(
            self.statements
                .row(index.as_u32())
                .ok_or(StatementError::Table)?,
        )
    }

    pub(super) fn arm(&self, index: MatchArmIndex) -> Result<ArmView<'a>> {
        row::arm(
            self.pool,
            self.arms.row(index.as_u32()).ok_or(StatementError::Table)?,
        )
    }
}
thread_local! {
    static OWNER_VISITS: std::cell::Cell<Option<usize>> = const { std::cell::Cell::new(None) };
}

fn visit_owner() {
    OWNER_VISITS.with(|visits| {
        if let Some(count) = visits.get() {
            visits.set(Some(count + 1));
        }
    });
}
