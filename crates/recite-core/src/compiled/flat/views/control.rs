use super::RowSource;
use crate::compiled::{
    ChoiceIndex, ChoiceRange, CompiledDivertTarget, CompiledMatchPattern, CompiledStatementKind,
    EffectIndex, LineIndex, MatchArmIndex, MatchArmRange, SourceMapIndex, StatementIndex,
    StatementRange, calls::ordered_calls,
};

use super::super::{
    condition::{Conditions, RootView},
    statements::StatementKind,
};
use super::{
    DialogueReadError, DialogueRef, MatchPatternView, Read, Rows, at, ordinal, sequence::bounds,
};

mod condition;
pub use condition::{CallView, ConditionChildren, ConditionRef, ConditionView};

#[derive(Clone, Debug)]
pub struct StatementView<'a> {
    pub kind: StatementKindView<'a>,
    pub source_map: SourceMapIndex,
}

#[derive(Clone, Debug)]
pub enum StatementKindView<'a> {
    Line(LineIndex),
    Prompt {
        line: Option<LineIndex>,
        choices: ChoiceRange,
    },
    Divert(CompiledDivertTarget),
    If {
        condition: ConditionRef<'a>,
        then_statements: StatementRange,
        else_statements: StatementRange,
    },
    Match {
        scrutinee: CallView<'a>,
        arms: MatchArmRange,
    },
    Effect(EffectIndex),
    End,
}

#[derive(Debug)]
pub struct MatchArmView<'a> {
    pub pattern: MatchPatternView<'a>,
    pub statements: StatementRange,
    pub source_map: SourceMapIndex,
}

impl<'a> DialogueRef<'a> {
    /// Every condition call, in the same stable function order as owned inspection.
    pub fn condition_calls(self) -> Read<Vec<CallView<'a>>> {
        let mut calls = Vec::new();
        let mut pending = Vec::new();
        for statement in self.statements().iter() {
            match statement?.kind {
                StatementKindView::Match { scrutinee, .. } => calls.push(scrutinee),
                StatementKindView::If { condition, .. } => pending.push(condition),
                _ => {}
            }
        }
        for index in 0..self.choice_count() {
            let index = ChoiceIndex::new(ordinal(index, "choice")?);
            pending.extend(self.choice(index)?.availability_requirement);
        }
        ordered_calls(
            calls,
            pending,
            |condition, calls, pending| {
                match condition.view()? {
                    ConditionView::Call(call) => calls.push(call),
                    ConditionView::And(parts) | ConditionView::Or(parts) => pending.extend(parts),
                    ConditionView::Not(inner) => pending.push(inner),
                }
                Ok(())
            },
            |left, right| left.function.cmp(right.function),
        )
    }

    #[inline]
    fn statement_count(self) -> usize {
        self.0.read(
            |asset| asset.statements.len(),
            |scene| scene.statements.statement_count() as usize,
        )
    }

    pub fn statements(self) -> Rows<'a, StatementView<'a>> {
        Rows::new(
            self,
            "statement",
            0..self.statement_count(),
            |asset, index| asset.statement(StatementIndex::new(index)),
        )
    }

    #[inline]
    pub fn statements_in(self, range: StatementRange) -> Read<Rows<'a, StatementView<'a>>> {
        let window = self.statement_range(range)?;
        Ok(Rows::new(self, "statement", window, |asset, index| {
            asset.statement(StatementIndex::new(index))
        }))
    }

    /// Check a statement range against this dialogue's table.
    #[inline]
    pub fn statement_range(self, range: StatementRange) -> Read<std::ops::Range<usize>> {
        bounds(
            "statements",
            self.statement_count(),
            range,
            StatementIndex::as_u32,
        )
    }

    #[inline]
    pub fn statement(self, index: StatementIndex) -> Read<StatementView<'a>> {
        self.0.rows().statement(index)
    }

    #[inline]
    pub fn match_arms(self, range: MatchArmRange) -> Read<Rows<'a, MatchArmView<'a>>> {
        let len = self.0.read(
            |asset| asset.match_arms.len(),
            |scene| scene.statements.arm_count() as usize,
        );
        let window = bounds("match arms", len, range, MatchArmIndex::as_u32)?;
        Ok(Rows::new(self, "match arm", window, |asset, index| {
            asset.match_arm(MatchArmIndex::new(index))
        }))
    }

    #[inline]
    pub fn match_arm(self, index: MatchArmIndex) -> Read<MatchArmView<'a>> {
        self.0.rows().match_arm(index)
    }
}

impl<'a> StatementKindView<'a> {
    fn owned(kind: &'a CompiledStatementKind) -> Self {
        match kind {
            CompiledStatementKind::Line(line) => Self::Line(*line),
            CompiledStatementKind::Prompt { line, choices } => Self::Prompt {
                line: *line,
                choices: *choices,
            },
            CompiledStatementKind::Divert(target) => Self::Divert(target.clone()),
            CompiledStatementKind::If {
                condition,
                then_statements,
                else_statements,
            } => Self::If {
                condition: ConditionRef::owned(condition),
                then_statements: *then_statements,
                else_statements: *else_statements,
            },
            CompiledStatementKind::Match { scrutinee, arms } => Self::Match {
                scrutinee: CallView::owned(scrutinee),
                arms: *arms,
            },
            CompiledStatementKind::Effect(effect) => Self::Effect(*effect),
            CompiledStatementKind::End => Self::End,
        }
    }

    fn flat(kind: StatementKind, conditions: &'a Conditions<'a>) -> Read<Self> {
        Ok(match kind {
            StatementKind::Line(line) => Self::Line(line),
            StatementKind::Prompt { line, choices } => Self::Prompt { line, choices },
            StatementKind::Divert(target) => Self::Divert(target),
            StatementKind::If {
                root,
                then_statements,
                else_statements,
            } => Self::If {
                condition: ConditionRef::flat(conditions, root)?,
                then_statements,
                else_statements,
            },
            StatementKind::Match { root, arms } => {
                let Ok(RootView::DirectCall(call)) = conditions.root(root) else {
                    return Err(DialogueReadError::InvalidRow("match call root"));
                };
                Self::Match {
                    scrutinee: CallView::flat(conditions, call)?,
                    arms,
                }
            }
            StatementKind::Effect(effect) => Self::Effect(effect),
            StatementKind::End => Self::End,
        })
    }
}

impl<'a> RowSource<'a> {
    #[inline]
    pub(in crate::compiled) fn statement(self, index: StatementIndex) -> Read<StatementView<'a>> {
        let at_index = index.as_u32() as usize;
        self.read(
            |asset| {
                at(asset.statements.get(at_index), "statement", at_index).map(|row| StatementView {
                    kind: StatementKindView::owned(&row.kind),
                    source_map: row.source_map,
                })
            },
            |scene| {
                let (kind, source_map) =
                    scene
                        .statements
                        .project(index)
                        .map_err(|_| DialogueReadError::Index {
                            table: "statement",
                            index: at_index,
                        })?;
                Ok(StatementView {
                    kind: StatementKindView::flat(kind, &scene.conditions)?,
                    source_map,
                })
            },
        )
    }

    #[inline]
    pub(in crate::compiled) fn match_arm(self, index: MatchArmIndex) -> Read<MatchArmView<'a>> {
        let at_index = index.as_u32() as usize;
        self.read(
            |asset| {
                at(asset.match_arms.get(at_index), "match arm", at_index).map(|row| MatchArmView {
                    pattern: match &row.pattern {
                        CompiledMatchPattern::Wildcard => MatchPatternView::Wildcard,
                        CompiledMatchPattern::Variant(value) => MatchPatternView::Variant(value),
                    },
                    statements: row.statements,
                    source_map: row.source_map,
                })
            },
            |scene| {
                let row = scene
                    .statements
                    .arm(index)
                    .map_err(|_| DialogueReadError::Index {
                        table: "match arm",
                        index: at_index,
                    })?;
                Ok(MatchArmView {
                    pattern: row.pattern,
                    statements: row.statements,
                    source_map: row.source_map,
                })
            },
        )
    }
}
