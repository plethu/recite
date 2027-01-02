use crate::compiled::{
    CompiledArgument, CompiledConditionCall, CompiledConditionExpression, CompiledMatchArm,
    CompiledMatchPattern, CompiledStatement, CompiledStatementKind, MatchArmIndex,
};

use super::super::{
    FlatAssetError,
    views::{
        ArgumentView, Arguments, CallView, ConditionRef, ConditionView, DialogueRef,
        MatchPatternView, StatementKindView,
    },
};
use super::{rows, scalar, typed};

pub(super) fn arguments(args: Arguments<'_>) -> Result<Vec<CompiledArgument>, FlatAssetError> {
    args.iter()
        .map(|arg| {
            Ok(match typed(arg)? {
                ArgumentView::Identifier(name) => CompiledArgument::Identifier(name.into()),
                ArgumentView::Value(value) => CompiledArgument::Value(scalar(value)),
            })
        })
        .collect()
}

fn call(call: CallView<'_>) -> Result<CompiledConditionCall, FlatAssetError> {
    Ok(CompiledConditionCall {
        function: call.function.into(),
        args: arguments(call.args)?,
    })
}

pub(super) fn expression(
    condition: ConditionRef<'_>,
) -> Result<CompiledConditionExpression, FlatAssetError> {
    use CompiledConditionExpression::{And, Call, Not, Or};
    Ok(match typed(condition.view())? {
        ConditionView::Call(view) => Call(call(view)?),
        ConditionView::And(children) => And(children.map(expression).collect::<Result<_, _>>()?),
        ConditionView::Or(children) => Or(children.map(expression).collect::<Result<_, _>>()?),
        ConditionView::Not(child) => Not(Box::new(expression(child)?)),
    })
}

pub(super) fn statements(
    dialogue: DialogueRef<'_>,
    count: u32,
) -> Result<Vec<CompiledStatement>, FlatAssetError> {
    let statements = dialogue.statements();
    rows(count, |ordinal| {
        let statement = typed(statements.get(ordinal as usize))?;
        let kind = match statement.kind {
            StatementKindView::Line(index) => CompiledStatementKind::Line(index),
            StatementKindView::Prompt { line, choices } => {
                CompiledStatementKind::Prompt { line, choices }
            }
            StatementKindView::Divert(target) => CompiledStatementKind::Divert(target),
            StatementKindView::If {
                condition,
                then_statements,
                else_statements,
            } => CompiledStatementKind::If {
                condition: expression(condition)?,
                then_statements,
                else_statements,
            },
            StatementKindView::Match { scrutinee, arms } => CompiledStatementKind::Match {
                scrutinee: call(scrutinee)?,
                arms,
            },
            StatementKindView::Effect(effect) => CompiledStatementKind::Effect(effect),
            StatementKindView::End => CompiledStatementKind::End,
        };
        Ok(CompiledStatement {
            kind,
            source_map: statement.source_map,
        })
    })
}

pub(super) fn match_arms(
    dialogue: DialogueRef<'_>,
    count: u32,
) -> Result<Vec<CompiledMatchArm>, FlatAssetError> {
    rows(count, |ordinal| {
        let arm = typed(dialogue.match_arm(MatchArmIndex::new(ordinal)))?;
        let pattern = match arm.pattern {
            MatchPatternView::Wildcard => CompiledMatchPattern::Wildcard,
            MatchPatternView::Variant(text) => CompiledMatchPattern::Variant(text.into()),
        };
        Ok(CompiledMatchArm {
            pattern,
            statements: arm.statements,
            source_map: arm.source_map,
        })
    })
}
