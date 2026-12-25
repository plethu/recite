//! `<<if>>` as `:if` or `:match`.
use recite_core::lexical::{is_name, is_symbol};

use super::expression::{self, Expression};
use super::lower::{Lowering, Next};
use super::syntax::Branch;
use super::values;
use crate::ImportError;
use crate::dialogue::statements::{Case, Statement as Record};

pub(super) struct Conditional<'b, 's> {
    /// `None` for `<<else>>`.
    condition: Option<Expression<'s>>,
    branch: &'b Branch<'s>,
}

impl<'n, 's> Lowering<'n, '_, 's> {
    /// Each branch with its condition, leaving out the ones Recite can't have.
    pub(super) fn conditions<'b>(
        &mut self,
        branches: &'b [Branch<'s>],
    ) -> Vec<Conditional<'b, 's>> {
        branches
            .iter()
            .filter_map(|branch| {
                let condition = match branch.condition.map(expression::parse).transpose() {
                    Ok(condition) => condition,
                    Err(detail) => {
                        self.problem(branch.at, detail);
                        return None;
                    }
                };
                Some(Conditional { condition, branch })
            })
            .collect()
    }

    /// `:if` for a condition, and `:match` for branches that compare one function's answer.
    pub(super) fn branches(
        &mut self,
        branches: &[Conditional<'n, 's>],
        next: &Next,
    ) -> Result<Vec<Record<'static>>, ImportError> {
        let Some((first, rest)) = branches.split_first() else {
            return Ok(Vec::new());
        };
        let schema = self.project.schema;
        let Some(condition) = &first.condition else {
            return self.statements(&first.branch.body, next);
        };
        let Expression::Equals(call, _) = condition else {
            let condition = match values::condition(condition, schema) {
                Ok(condition) => condition,
                Err(detail) => {
                    self.problem(first.branch.at, detail);
                    return Ok(Vec::new());
                }
            };
            return Ok(vec![Record::If {
                condition,
                then: self.statements(&first.branch.body, next)?,
                otherwise: self.branches(rest, next)?,
            }]);
        };
        let compared = |branch: &Conditional<'_, 's>| match &branch.condition {
            Some(Expression::Equals(other, value)) if other == call => Some((*value).to_owned()),
            _ => None,
        };
        let mut cases: Vec<Case<'static>> = Vec::new();
        let mut rest = branches;
        while let Some((branch, after)) = rest.split_first()
            && let Some(value) = compared(branch)
        {
            rest = after;
            if cases
                .iter()
                .any(|case| case.value.as_deref() == Some(&value))
            {
                self.unreachable(branch.branch.at);
                continue;
            }
            if !(is_symbol(&value) || is_name(&value)) || value == "_" {
                let detail = format!("A case in Recite has to be one word, unlike `{value}`.");
                self.problem(branch.branch.at, detail);
            }
            cases.push(Case {
                value: Some(value.into()),
                statements: self.statements(&branch.branch.body, next)?,
            });
        }
        if !rest.is_empty() {
            cases.push(Case {
                value: None,
                statements: self.branches(rest, next)?,
            });
        }
        match values::call(call, schema) {
            Ok(call) => Ok(vec![Record::Match { call, cases }]),
            Err(detail) => {
                self.problem(first.branch.at, detail);
                Ok(Vec::new())
            }
        }
    }
}
