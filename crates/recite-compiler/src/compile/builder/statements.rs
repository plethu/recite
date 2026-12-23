use recite_core::{
    ast::{Choice, DivertTarget, Effect, IfBranch, Line, Statement},
    compiled::{
        CompiledStatement, CompiledStatementKind, SourceMapIndex, StatementIndex, StatementRange,
    },
};

use super::{AssetBuilder, ReservedStatement, StatementPlan, StatementSlot};
use crate::compile::CompileError;
use crate::compile::convert::{compile_condition_call, compile_condition_expression};
use crate::compile::table::usize_to_u32;

impl AssetBuilder<'_> {
    pub(super) fn compile_statement_range(
        &mut self,
        statements: &[Statement],
    ) -> Result<StatementRange, CompileError> {
        let start = StatementIndex::new(usize_to_u32("statements", self.statements.len())?);
        let mut reserved = Vec::new();
        let mut index = 0;

        while let Some(statement) = statements.get(index) {
            index += 1;
            let (span, plan) = match statement {
                Statement::Comment(_) => continue,
                Statement::Choice(choice) => {
                    let (choices, consumed) = standalone_prompt(choice, &statements[index..]);
                    index += consumed;
                    (&choice.span, StatementPlan::StandalonePrompt(choices))
                }
                Statement::Line(line) => (&line.span, StatementPlan::Line(line)),
                Statement::Divert(divert) => (&divert.span, StatementPlan::Divert(&divert.target)),
                Statement::If(branch) => (&branch.span, StatementPlan::If(branch)),
                Statement::Match(branch) => (&branch.span, StatementPlan::Match(branch)),
                Statement::Effect(effect) => (&effect.span, StatementPlan::Effect(effect)),
            };
            let source_map = self.push_source_map(span)?;
            reserved.push(ReservedStatement {
                slot: self.reserve_statement(source_map),
                plan,
            });
        }

        let emitted = reserved
            .len()
            .try_into()
            .map_err(|_| CompileError::TableIndexOverflow {
                table: "statements",
                len: reserved.len(),
            })?;
        for statement in reserved {
            self.fill_statement(statement)?;
        }

        Ok(StatementRange::new(start, emitted))
    }

    fn fill_statement(&mut self, statement: ReservedStatement<'_>) -> Result<(), CompileError> {
        let kind = match statement.plan {
            StatementPlan::Line(line) => self.compile_line_statement_kind(line)?,
            StatementPlan::StandalonePrompt(choices) => {
                self.compile_standalone_prompt_kind(choices)?
            }
            StatementPlan::Divert(target) => self.compile_divert_statement_kind(target)?,
            StatementPlan::If(branch) => self.compile_if_statement_kind(branch)?,
            StatementPlan::Match(branch) => self.compile_match_statement_kind(branch)?,
            StatementPlan::Effect(effect) => self.compile_effect_statement_kind(effect)?,
        };
        self.statements[statement.slot.0].kind = kind;

        Ok(())
    }

    fn compile_line_statement_kind(
        &mut self,
        line: &Line,
    ) -> Result<CompiledStatementKind, CompileError> {
        let line_index = self.compile_line_row(line)?;
        if line.statements.is_empty() {
            return Ok(CompiledStatementKind::Line(line_index));
        }

        // Validation admits only choices under a line; this mirrors the builder's other
        // `InvalidValidatedInput` guards rather than panicking if that ever changes.
        let choices = line
            .statements
            .iter()
            .map(|statement| match statement {
                Statement::Choice(choice) => Ok(choice),
                _ => Err(CompileError::InvalidValidatedInput(
                    "validated line has a child statement other than a choice".to_owned(),
                )),
            })
            .collect::<Result<Vec<_>, _>>()?;
        let choices = self.compile_choices(choices)?;
        Ok(CompiledStatementKind::Prompt {
            line: Some(line_index),
            choices,
        })
    }

    fn compile_standalone_prompt_kind(
        &mut self,
        choices: Vec<&Choice>,
    ) -> Result<CompiledStatementKind, CompileError> {
        let choices = self.compile_choices(choices)?;
        Ok(CompiledStatementKind::Prompt {
            line: None,
            choices,
        })
    }

    fn compile_divert_statement_kind(
        &mut self,
        target: &DivertTarget,
    ) -> Result<CompiledStatementKind, CompileError> {
        Ok(match target {
            DivertTarget::Block(_) => {
                CompiledStatementKind::Divert(self.compile_divert_target(target)?)
            }
            DivertTarget::End => CompiledStatementKind::End,
        })
    }

    fn compile_if_statement_kind(
        &mut self,
        branch: &IfBranch,
    ) -> Result<CompiledStatementKind, CompileError> {
        let then_statements = self.compile_statement_range(&branch.then_statements)?;
        let else_statements = self.compile_statement_range(&branch.else_statements)?;
        Ok(CompiledStatementKind::If {
            condition: compile_condition_expression(&branch.condition, self.schema)?,
            then_statements,
            else_statements,
        })
    }

    fn compile_match_statement_kind(
        &mut self,
        branch: &recite_core::ast::MatchBranch,
    ) -> Result<CompiledStatementKind, CompileError> {
        let arms = self.compile_match_arms(&branch.arms)?;
        Ok(CompiledStatementKind::Match {
            scrutinee: compile_condition_call(&branch.scrutinee, self.schema)?,
            arms,
        })
    }

    fn compile_effect_statement_kind(
        &mut self,
        effect: &Effect,
    ) -> Result<CompiledStatementKind, CompileError> {
        let effect_index = self.compile_effect_row(effect)?;
        Ok(CompiledStatementKind::Effect(effect_index))
    }

    fn reserve_statement(&mut self, source_map: SourceMapIndex) -> StatementSlot {
        let slot = StatementSlot(self.statements.len());
        self.statements.push(CompiledStatement {
            kind: CompiledStatementKind::End,
            source_map,
        });
        slot
    }
}

/// Gathers a standalone prompt: `first` and the choices that follow it, skipping interleaved
/// comments. Also returns how many following statements the prompt consumed.
fn standalone_prompt<'b>(
    first: &'b Choice,
    following: &'b [Statement],
) -> (Vec<&'b Choice>, usize) {
    let mut choices = vec![first];
    let mut consumed = 0;
    for statement in following {
        match statement {
            Statement::Choice(choice) => choices.push(choice),
            Statement::Comment(_) => {}
            _ => break,
        }
        consumed += 1;
    }
    (choices, consumed)
}
