use std::cmp::Ordering;

use super::{
    CompiledConditionCall, CompiledConditionExpression, CompiledDialoguePayload,
    CompiledStatementKind,
};

impl CompiledDialoguePayload {
    /// Every condition call in the dialogue, sorted by function.
    #[must_use]
    pub fn condition_calls(&self) -> Vec<&CompiledConditionCall> {
        let mut calls = Vec::new();
        let mut pending = Vec::new();
        for statement in &self.statements {
            match &statement.kind {
                CompiledStatementKind::If { condition, .. } => pending.push(condition),
                CompiledStatementKind::Match { scrutinee, .. } => calls.push(scrutinee),
                _ => {}
            }
        }
        let requirements = self
            .choices
            .iter()
            .filter_map(|choice| choice.availability_requirement.as_ref());
        pending.extend(requirements);
        let Ok(calls) = ordered_calls(
            calls,
            pending,
            |condition, calls, pending| {
                match condition {
                    CompiledConditionExpression::Call(call) => calls.push(call),
                    CompiledConditionExpression::And(parts)
                    | CompiledConditionExpression::Or(parts) => pending.extend(parts),
                    CompiledConditionExpression::Not(inner) => pending.push(inner),
                }
                Ok::<_, !>(())
            },
            |left, right| left.function.cmp(&right.function),
        );
        calls
    }
}

pub(super) fn ordered_calls<C, Q, E>(
    mut calls: Vec<C>,
    mut pending: Vec<Q>,
    mut expand: impl FnMut(Q, &mut Vec<C>, &mut Vec<Q>) -> Result<(), E>,
    compare: impl FnMut(&C, &C) -> Ordering,
) -> Result<Vec<C>, E> {
    while let Some(condition) = pending.pop() {
        expand(condition, &mut calls, &mut pending)?;
    }
    calls.sort_by(compare);
    Ok(calls)
}
