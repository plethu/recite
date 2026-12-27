//! Labels in what's left out, which can still be jumped to.
use super::lower::{Lowering, Next};
use super::syntax::{Statement, StatementKind};
use crate::ImportError;

impl<'n, 's> Lowering<'n, '_, 's> {
    /// Gives each label in `statements` its block, when the statements themselves have none.
    pub(super) fn keep_labels(
        &mut self,
        statements: &'n [Statement<'s>],
        next: &Next,
    ) -> Result<(), ImportError> {
        for (index, statement) in statements.iter().enumerate() {
            if matches!(statement.kind, StatementKind::Label(_)) {
                self.block(&statements[index..], next)?;
                return Ok(());
            }
            if !statement.has_label() {
                continue;
            }
            let rest = &statements[index + 1..];
            let is_last = rest.iter().all(Statement::is_comment);
            let next = if is_last {
                next.clone()
            } else {
                Next::To(Some(self.block(rest, next)?.into()))
            };
            for body in statement.bodies() {
                self.keep_labels(body, &next)?;
            }
            return Ok(());
        }
        Ok(())
    }
}
