//! Conditionals as `:if` or `:match`.
use std::iter::Peekable;
use std::vec::IntoIter;

use recite_core::lexical::{is_name, is_symbol};
use recite_core::schema::{ConditionReturnType, ProjectSchema, SchemaTypeDefinition};

use super::expression::{self, Expression};
use super::lower::{Lowering, Next};
use super::syntax::Branch;
use super::values;
use crate::dialogue::statements::{Case, Statement as Record};
use crate::dialogue::values::{Call, Condition};
use crate::{ImportError, guidance::Advice};

pub(super) struct Conditional<'b, 's> {
    asked: Asked<'s>,
    branch: &'b Branch<'s>,
}

enum Asked<'s> {
    /// The branch that plays when no other does.
    Nothing,
    Condition(Condition<'static>),
    /// Whether a function's answer is `value`.
    Answer {
        function: expression::Call<'s>,
        call: Call<'static>,
        value: String,
    },
}

/// Whether the schema allows no answer from `function` but `cases`. An answer with no case is an
/// error in Recite, where other tools carry on.
fn covers_every_answer(cases: &[Case<'_>], function: &str, schema: Option<&ProjectSchema>) -> bool {
    let answers = schema.and_then(|schema| {
        let ConditionReturnType::Enum(name) = &schema.conditions.get(function)?.returns else {
            return None;
        };
        let SchemaTypeDefinition::Enum(definition) = schema.types.get(name)?;
        Some(&definition.values)
    });
    answers.is_some_and(|answers| {
        answers.iter().all(|answer| {
            cases
                .iter()
                .any(|case| case.value.as_deref() == Some(answer.as_str()))
        })
    })
}

impl<'n, 's> Lowering<'n, '_, 's> {
    /// Each branch with its condition, or none when Recite can't have one of them. Which branch
    /// plays depends on all the conditions before it.
    pub(super) fn conditions(
        &mut self,
        branches: &'n [Branch<'s>],
    ) -> Option<Vec<Conditional<'n, 's>>> {
        let mut conditionals = Vec::with_capacity(branches.len());
        for branch in branches {
            match self.asked(branch.condition.as_ref()) {
                Ok(asked) => conditionals.push(Conditional { asked, branch }),
                Err(detail) => self.problem(branch.at, detail),
            }
        }
        (conditionals.len() == branches.len()).then_some(conditionals)
    }

    fn asked(
        &mut self,
        condition: Option<&Result<Expression<'s>, Advice>>,
    ) -> Result<Asked<'s>, Advice> {
        let Some(condition) = condition else {
            return Ok(Asked::Nothing);
        };
        let (function, value) = match condition.as_ref().map_err(Advice::clone)? {
            Expression::Equals(function, value) => (function, &**value),
            condition => {
                return Ok(Asked::Condition(values::condition(
                    condition,
                    self.project,
                )?));
            }
        };
        if !(is_symbol(value) || is_name(value)) || value == "_" {
            return Err(format!(
                "A case in Recite has to be one word. Change `{value}` here and in your game."
            )
            .into());
        }
        Ok(Asked::Answer {
            call: values::call(function, self.project)?,
            function: function.clone(),
            value: value.to_owned(),
        })
    }

    /// `:if` for a condition, and `:match` for branches that compare one function's answer.
    pub(super) fn branches(
        &mut self,
        branches: Vec<Conditional<'n, 's>>,
        next: &Next,
    ) -> Result<Vec<Record<'static>>, ImportError> {
        self.rest(&mut branches.into_iter().peekable(), next)
    }

    fn rest(
        &mut self,
        branches: &mut Peekable<IntoIter<Conditional<'n, 's>>>,
        next: &Next,
    ) -> Result<Vec<Record<'static>>, ImportError> {
        let Some(Conditional { asked, branch }) = branches.next() else {
            return Ok(Vec::new());
        };
        let (function, call, value) = match asked {
            Asked::Nothing => return self.statements(&branch.body, next),
            Asked::Condition(condition) => {
                return Ok(vec![Record::If {
                    condition,
                    then: self.statements(&branch.body, next)?,
                    otherwise: self.rest(branches, next)?,
                }]);
            }
            Asked::Answer {
                function,
                call,
                value,
            } => (function, call, value),
        };
        let mut cases = vec![Case {
            value: Some(value.into()),
            statements: self.statements(&branch.body, next)?,
        }];
        let is_same = |conditional: &Conditional<'_, 's>| matches!(&conditional.asked, Asked::Answer { function: other, .. } if *other == function);
        while let Some(Conditional { asked, branch }) = branches.next_if(is_same) {
            let Asked::Answer { value, .. } = asked else {
                continue;
            };
            if cases
                .iter()
                .any(|case| case.value.as_deref() == Some(&value))
            {
                let last = branch.body.last().map_or(branch.at, |last| last.last);
                self.unreachable_lines(branch.at, last);
                continue;
            }
            cases.push(Case {
                value: Some(value.into()),
                statements: self.statements(&branch.body, next)?,
            });
        }
        let schema = self.project.schema;
        if branches.peek().is_some() || !covers_every_answer(&cases, function.function, schema) {
            cases.push(Case {
                value: None,
                statements: self.rest(branches, next)?,
            });
        }
        Ok(vec![Record::Match { call, cases }])
    }
}
