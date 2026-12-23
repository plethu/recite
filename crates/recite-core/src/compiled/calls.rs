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
        while let Some(condition) = pending.pop() {
            match condition {
                CompiledConditionExpression::Call(call) => calls.push(call),
                CompiledConditionExpression::And(parts)
                | CompiledConditionExpression::Or(parts) => {
                    pending.extend(parts);
                }
                CompiledConditionExpression::Not(inner) => pending.push(inner),
            }
        }
        calls.sort_by(|left, right| left.function.cmp(&right.function));
        calls
    }
}
