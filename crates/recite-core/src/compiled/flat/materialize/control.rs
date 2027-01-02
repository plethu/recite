use crate::compiled::{
    CompiledArgument, CompiledConditionCall, CompiledConditionExpression, CompiledMatchArm,
    CompiledMatchPattern, CompiledStatement, CompiledStatementKind, MatchArmIndex, StatementIndex,
};

use super::super::{
    FlatAssetError,
    argument::{ArgumentView, Arguments},
    condition::{Conditions, NodeView, RootView},
    scene::Scene,
    statements::{Pattern, StatementKind},
};
use super::{rows, scalar, typed};

pub(super) fn arguments(args: &Arguments<'_>) -> Result<Vec<CompiledArgument>, FlatAssetError> {
    args.iter()
        .map(|arg| {
            Ok(match typed(arg)? {
                ArgumentView::Identifier(name) => CompiledArgument::Identifier(name.into()),
                ArgumentView::Value(value) => CompiledArgument::Value(scalar(value)),
            })
        })
        .collect()
}

fn call(forest: &Conditions<'_>, ordinal: u32) -> Result<CompiledConditionCall, FlatAssetError> {
    let call = typed(forest.call(ordinal))?;
    Ok(CompiledConditionCall {
        function: call.function.into(),
        args: arguments(&call.args)?,
    })
}

pub(super) fn expression(
    forest: &Conditions<'_>,
    root: u32,
) -> Result<CompiledConditionExpression, FlatAssetError> {
    match typed(forest.root(root))? {
        RootView::Expression(ordinal) => node(forest, ordinal),
        RootView::DirectCall(_) => Err(FlatAssetError::corrupt("condition expression root")),
    }
}

fn node(
    forest: &Conditions<'_>,
    ordinal: u32,
) -> Result<CompiledConditionExpression, FlatAssetError> {
    use CompiledConditionExpression::{And, Call, Not, Or};
    Ok(match typed(forest.node(ordinal))? {
        NodeView::Call(ordinal) => Call(call(forest, ordinal)?),
        NodeView::And(children) => And(children
            .map(|child| node(forest, child))
            .collect::<Result<_, _>>()?),
        NodeView::Or(children) => Or(children
            .map(|child| node(forest, child))
            .collect::<Result<_, _>>()?),
        NodeView::Not(child) => Not(Box::new(node(forest, child)?)),
    })
}

pub(super) fn statements(scene: &Scene<'_>) -> Result<Vec<CompiledStatement>, FlatAssetError> {
    rows(scene.statements.statement_count(), |ordinal| {
        let statement = typed(scene.statements.statement(StatementIndex::new(ordinal)))?;
        let kind = match statement.kind {
            StatementKind::Line(index) => CompiledStatementKind::Line(index),
            StatementKind::Prompt { line, choices } => {
                CompiledStatementKind::Prompt { line, choices }
            }
            StatementKind::Divert(target) => CompiledStatementKind::Divert(target),
            StatementKind::If {
                root,
                then_statements,
                else_statements,
            } => CompiledStatementKind::If {
                condition: expression(&scene.conditions, root)?,
                then_statements,
                else_statements,
            },
            StatementKind::Match { root, arms } => {
                let RootView::DirectCall(ordinal) = typed(scene.conditions.root(root))? else {
                    return Err(FlatAssetError::corrupt("match call root"));
                };
                CompiledStatementKind::Match {
                    scrutinee: call(&scene.conditions, ordinal)?,
                    arms,
                }
            }
            StatementKind::Effect(effect) => CompiledStatementKind::Effect(effect),
            StatementKind::End => CompiledStatementKind::End,
        };
        Ok(CompiledStatement {
            kind,
            source_map: statement.source_map,
        })
    })
}

pub(super) fn match_arms(scene: &Scene<'_>) -> Result<Vec<CompiledMatchArm>, FlatAssetError> {
    rows(scene.statements.arm_count(), |ordinal| {
        let arm = typed(scene.statements.arm(MatchArmIndex::new(ordinal)))?;
        let pattern = match arm.pattern {
            Pattern::Wildcard => CompiledMatchPattern::Wildcard,
            Pattern::Variant(text) => CompiledMatchPattern::Variant(text.into()),
        };
        Ok(CompiledMatchArm {
            pattern,
            statements: arm.statements,
            source_map: arm.source_map,
        })
    })
}
